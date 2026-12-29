//! Lossless patch projection for an opt-in Knowledge revision workflow.
//! The existing revision validator and proposal/apply transaction remain the
//! only authority. Exact reconstruction cannot approve or publish a revision.
use super::knowledge_distillation as kd;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PatchReply {
    message: String,
    missing_evidence: Vec<String>,
    patch: Option<Patch>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Patch {
    base_content_hash: String,
    body_edits: Vec<BodyEdit>,
    claim_edits: Vec<ClaimEdit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyEdit {
    before: String,
    after: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClaimEdit {
    action: Action,
    claim_id: String,
    binding: Option<kd::ClaimBinding>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Add,
    Replace,
    Remove,
}

/// Produce the *complete* original GenerationResult candidate after only
/// exact, bounded, nonoverlapping edits. No native database write occurs.
pub(crate) fn reconstruct(base: &Value, reply: PatchReply) -> Result<Value, String> {
    if reply.message.trim().is_empty() || !reply.missing_evidence.is_empty() {
        return Err("revision_patch_requires_full_revision".into());
    }
    let patch = reply.patch.ok_or("revision_patch_declined")?;
    if base["contentHash"].as_str() != Some(patch.base_content_hash.as_str()) {
        return Err("revision_patch_base_hash_mismatch".into());
    }
    let original = base["result"]["article"]["bodyMarkdown"].as_str()
        .ok_or("revision_patch_missing_body")?;
    if base["bodyMarkdown"].as_str() != Some(original) {
        return Err("revision_patch_base_body_mismatch".into());
    }
    if patch.body_edits.len() > 16 || patch.claim_edits.len() > 24
        || patch.body_edits.is_empty() && patch.claim_edits.is_empty()
    {
        return Err("revision_patch_invalid_edit_count".into());
    }
    // Resolve every patch against the unchanged original. Applying in reverse
    // byte order preserves offsets and does not let one replacement create
    // another target. UTF-8 boundaries are guaranteed by str::match_indices.
    let mut ranges = Vec::new();
    let mut added = 0usize;
    for edit in patch.body_edits {
        if edit.before.trim().is_empty() || edit.before == edit.after
            || edit.before.len() > 20_000 || edit.after.len() > 20_000
        {
            return Err("revision_patch_invalid_body_edit".into());
        }
        added = added.saturating_add(edit.after.len());
        if added > 80_000 {
            return Err("revision_patch_body_edit_limit".into());
        }
        let start = original.find(&edit.before).ok_or("revision_patch_before_missing")?;
        // Also detect overlapping occurrences, which match_indices would
        // otherwise skip. Start at the next UTF-8 character boundary.
        let next = start + edit.before.chars().next().unwrap().len_utf8();
        if original[next..].contains(&edit.before) {
            return Err("revision_patch_before_ambiguous".into());
        }
        ranges.push((start, start + edit.before.len(), edit.after));
    }
    ranges.sort_by_key(|(start, _, _)| *start);
    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err("revision_patch_overlapping_edits".into());
    }
    let mut body = original.to_owned();
    for (start, end, replacement) in ranges.into_iter().rev() {
        body.replace_range(start..end, &replacement);
    }
    let mut candidate = base["result"].clone();
    candidate["article"]["bodyMarkdown"] = json!(body);
    let claims = candidate["article"]["claimBindings"].as_array_mut()
        .ok_or("revision_patch_missing_claim_bindings")?;
    let mut seen = HashSet::new();
    if claims.iter().any(|claim| claim["claimId"].as_str().is_none_or(|id| id.is_empty() || !seen.insert(id.to_owned()))) {
        return Err("revision_patch_duplicate_base_claim_id".into());
    }
    let mut edited = HashSet::new();
    for edit in patch.claim_edits {
        if edit.claim_id.trim().is_empty() || edit.claim_id.len() > 256 || !edited.insert(edit.claim_id.clone()) {
            return Err("revision_patch_invalid_claim_id".into());
        }
        let pos = claims.iter().position(|claim| claim["claimId"].as_str() == Some(edit.claim_id.as_str()));
        match (edit.action, pos, edit.binding) {
            (Action::Remove, Some(index), None) => { claims.remove(index); }
            (Action::Replace, Some(index), Some(binding)) if binding.claim_id == edit.claim_id => {
                claims[index] = serde_json::to_value(binding).map_err(|e| e.to_string())?;
            }
            (Action::Add, None, Some(binding)) if binding.claim_id == edit.claim_id => {
                claims.push(serde_json::to_value(binding).map_err(|e| e.to_string())?);
            }
            _ => return Err("revision_patch_claim_edit_mismatch".into()),
        }
    }
    // Deserialize to the exact canonical type before the existing
    // prepare_reply authority/evidence validation. Unchanged fields have
    // not been re-authored, and only the reviewer can apply this candidate.
    let candidate: kd::GenerationResult = serde_json::from_value(candidate)
        .map_err(|_| "revision_patch_invalid_candidate")?;
    Ok(json!({"message":reply.message,"missingEvidence":[],"candidate":candidate}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Value {
        let body = "서두: 원문 유지. Hall A cost $500. Hall A access confirmed. 끝: 원문 유지.";
        json!({"contentHash":"base-hash","bodyMarkdown":body,"result":{
            "article":{"type":"concept","title":"Venue","bodyMarkdown":body,
                "applicability":{"summary":"","representativeQuestions":[],"helpsWith":[],"conditions":[],"exclusions":[],"sourceRefs":[]},
                "claimBindings":[],"assumptionBindings":[],"finalOutcomes":[],"imageDecisions":[]},
            "ideas":[{"id":"idea","title":"Preserve","bodyMarkdown":"Exact existing idea","disposition":"deferred","reconsiderationConditions":[],"sourceRefs":[]}],
            "qualityFindings":[]}})
    }

    fn patch(edits: Value, claims: Value) -> PatchReply {
        serde_json::from_value(json!({"message":"Ready for review","missingEvidence":[],"patch":{
            "baseContentHash":"base-hash","bodyEdits":edits,"claimEdits":claims}})).unwrap()
    }

    #[test]
    fn reconstruct_preserves_unaffected_prose_and_metadata_exactly() {
        let base = base();
        let proposal = reconstruct(&base,patch(json!([
            {"before":"Hall A cost $500.","after":"Hall A cost $540."},
            {"before":"Hall A access confirmed.","after":"Hall A access confirmed; Hall C remained uncertain."}
        ]),json!([]))).unwrap();
        assert_eq!(proposal["candidate"]["article"]["bodyMarkdown"],
            "서두: 원문 유지. Hall A cost $540. Hall A access confirmed; Hall C remained uncertain. 끝: 원문 유지.");
        assert_eq!(proposal["candidate"]["ideas"][0]["bodyMarkdown"],base["result"]["ideas"][0]["bodyMarkdown"]);
        assert_eq!(proposal["candidate"]["article"]["applicability"],base["result"]["article"]["applicability"]);
        assert_eq!(base["result"]["article"]["bodyMarkdown"],base["bodyMarkdown"]);
    }

    #[test]
    fn reconstruct_rejects_ambiguity_overlap_missing_base_and_invalid_claim_edit() {
        let base = base();
        for edits in [
            json!([{"before":"원문 유지.","after":"new"}]),
            json!([{"before":"missing","after":"new"}]),
            json!([{"before":"Hall A cost $500.","after":"new"},{"before":"cost $500.","after":"replacement"}]),
            json!([{"before":"","after":"new"}]),
        ] {
            assert!(reconstruct(&base,patch(edits,json!([]))).is_err());
        }
        assert!(reconstruct(&base,patch(json!([]),json!([{"action":"remove","claimId":"unknown","binding":null}]))).is_err());
        let mut wrong = base;
        wrong["contentHash"] = json!("stale");
        assert!(reconstruct(&wrong,patch(json!([{"before":"Hall A cost $500.","after":"Hall A cost $540."}]),json!([]))).is_err());
    }
}
