//! Optional lossless claim metadata. Generated article prose stays unchanged.
use super::PromptId;
use serde_json::{json, Value};

pub(super) const INSTRUCTION: &str = "\nCompact claim wire encoding: article.bodyMarkdown remains the full ordinary Markdown string. In each article.claimBindings item, statement may be {\"sourceRefIndex\":0} (zero-based index into that claim's own sourceRefs) ONLY when the intended statement is exactly that selected source's quote, including any explicitly selected exact substring. Otherwise supply the literal statement. bodyLocator may be {\"start\":\"exact unique beginning\",\"end\":\"exact unique ending\"}; both markers must be nonempty, occur exactly once each in bodyMarkdown, and end must occur at or after start. The controller copies the exact inclusive original span, with every intermediate character. Choose literal bodyLocator if a span cannot be represented unambiguously, or for a locator outside bodyMarkdown. Use literal text for short fields where copying a reference is not shorter. Keep each epistemicState, sourceRef, claim and complete article intact. Do not replace, shorten, omit or synthesize evidence with this encoding. The normal canonical body/source/authority validation still applies. A rejectedCandidate in validationFeedback is canonical; generate the requested compact wire again.";

pub(super) fn enabled(id: PromptId, context: &Value) -> bool {
    id == PromptId::KnowledgeDraft && context["claimWireFormat"] == "exact_claim_spans_v1" && super::knowledge_citations::enabled(id, context)
}

pub(super) fn wire_schema(id: PromptId, schema: &mut Value) -> Result<(), String> {
    let variants = &crate::agents::contracts::for_prompt(id).output.schema_variants;
    for (field, variant) in [("statement", "compact_claim_statement"), ("bodyLocator", "compact_claim_locator")] {
        schema["$defs"]["ClaimBinding"]["properties"][field] = variants.get(variant).ok_or("missing compact claim schema")?.clone();
    }
    Ok(())
}

fn unique_offset(body: &str, marker: &str) -> Result<usize,String> {
    // Bound marker search, reject overlapping duplicate matches as ambiguous.
    if marker.is_empty() || marker.len() > 256 { return Err("invalid compact claim marker".into()); }
    let mut offsets = body.char_indices().filter_map(|(i,_)| body[i..].starts_with(marker).then_some(i));
    let first = offsets.next().ok_or("compact claim marker absent from exact article")?;
    if offsets.next().is_some() { return Err("ambiguous compact claim marker".into()); }
    Ok(first)
}

pub(super) fn restore(output: &mut Value) -> Result<(), String> {
    // Called only after exact sourceRef catalogue expansion, never before.
    let article = output.get_mut("article").and_then(Value::as_object_mut).ok_or("missing compact claim article")?;
    let body = article.get("bodyMarkdown").and_then(Value::as_str).ok_or("missing exact article body")?.to_owned();
    let Some(claims) = article.get_mut("claimBindings").and_then(Value::as_array_mut) else { return Ok(()); };
    for claim in claims {
        if let Some(alias) = claim["statement"].as_object() {
            if alias.len()!=1 { return Err("invalid compact statement reference".into()); }
            let index = alias.get("sourceRefIndex").and_then(Value::as_u64).and_then(|n|usize::try_from(n).ok()).ok_or("invalid compact sourceRefIndex")?;
            let quote = claim["sourceRefs"].as_array().and_then(|refs|refs.get(index)).and_then(|r|r["quote"].as_str()).filter(|q|!q.trim().is_empty()).ok_or("unknown compact claim sourceRefIndex")?.to_owned();
            claim["statement"] = json!(quote);
        }
        if let Some(alias) = claim["bodyLocator"].as_object() {
            if alias.len()!=2 { return Err("invalid compact locator span".into()); }
            let start = alias.get("start").and_then(Value::as_str).ok_or("missing compact locator start")?;
            let end = alias.get("end").and_then(Value::as_str).ok_or("missing compact locator end")?;
            let first = unique_offset(&body,start)?;
            let last = unique_offset(&body,end)?;
            let finish = last + end.len();
            if last < first || finish < first + start.len() { return Err("reversed compact locator span".into()); }
            claim["bodyLocator"] = json!(&body[first..finish]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_claim_reconstructs_exact_literal_without_guessing() {
        let text="Title\n\nUnique start, approved scope. 안됨. Unique end.\n\nOther facts.";
        let quote="Recorded original quote, 35 dollars.";
        let wire=json!({"article":{"bodyMarkdown":text,"claimBindings":[{"statement":{"sourceRefIndex":0},"bodyLocator":{"start":"Unique start","end":"Unique end."},"sourceRefs":[{"quote":quote}],"epistemicState":"reported"}]}});
        let mut restored=wire.clone(); restore(&mut restored).unwrap();
        assert_eq!(restored["article"]["bodyMarkdown"],text);
        assert_eq!(restored["article"]["claimBindings"][0]["statement"],quote);
        assert_eq!(restored["article"]["claimBindings"][0]["bodyLocator"],"Unique start, approved scope. 안됨. Unique end.");
        assert_eq!(restored["article"]["claimBindings"][0]["epistemicState"],"reported");
        for invalid in [json!({"start":"not present","end":"Unique end."}),json!({"start":"Unique end.","end":"Unique start"}),json!({"start":"Unique","end":"Unique end."}),json!({"start":"Unique start","end":""})] {
            let mut bad=wire.clone();bad["article"]["claimBindings"][0]["bodyLocator"]=invalid;
            assert!(restore(&mut bad).is_err());
        }
        let mut bad=wire.clone();bad["article"]["claimBindings"][0]["statement"]=json!({"sourceRefIndex":1}); assert!(restore(&mut bad).is_err());
        assert!(unique_offset("aaaa","aaa").is_err());
        assert_eq!(unique_offset("가나다마바","나다").unwrap(),3);
    }
}
