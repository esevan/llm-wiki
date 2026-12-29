//! Compact, lossless Knowledge citation transport. Canonical SourceRef remains
//! unchanged; aliases are scoped to this request and expanded before the
//! existing schema, exact source binding and semantic domain validators.
use super::PromptId;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(crate) const WIRE_INSTRUCTION: &str = "\nCompact citation wire format: every sourceRefs entry must use only citationId and quote. Copy the exact citationId from citationCatalog. Set quote:null to copy that entry's full exact sourceRef quote, or quote to a nonempty continuous exact substring when a shorter citation is necessary. The controller restores the full canonical SourceRef. Never invent an ID or quote. This encoding changes only metadata representation, not the requested article or supporting facts.";

/// This second wire representation avoids repeating model-authored article
/// prose in each claim locator. It never changes canonical storage.
pub(crate) const BLOCKS_WIRE_INSTRUCTION: &str = "\nArticle blocks wire format (overrides only bodyMarkdown/claimBindings encoding): Return article.bodyBlocks, an ordered array of exact authored Markdown fragments. The controller concatenates them with NO inserted separators, so include every space/newline needed for the same complete article, including headings, tables, images, and prose. Split fragments at claim boundaries where useful. Instead of repeating prose, set claimBindings.bodyLocator to the zero-based index of the fragment that carries the claim (0 is the first fragment); use an exact literal locator string if the claim spans fragments, appears only in finalOutcomes, or cannot use one index. Empty literal retains the canonical statement-in-body convention. claimBindings.statement can be null ONLY to copy the resolved nonempty locator verbatim; otherwise retain the full original claim statement, particularly authoritative recorded claims whose wording and epistemicState must not change. Keep every supporting sourceRef and every material detail. Do not shorten, omit or summarize content for this representation. Other metadata remains canonical. Both the compact citation and article blocks wire formats apply. In a repair attempt validationFeedback.rejectedCandidate has the canonical format; produce the requested blocks wire format again.";

pub(crate) fn blocks_enabled(id: PromptId, context: &Value) -> bool {
    enabled(id, context) && context["articleWireFormat"] == "body_blocks_v1"
}

pub(crate) fn enabled(id: PromptId, context: &Value) -> bool {
    id == PromptId::KnowledgeDraft && context["citationWireFormat"] == "catalog_id_v1"
}

fn catalogue(context: &Value) -> Result<BTreeMap<String, Value>, String> {
    let mut result = BTreeMap::new();
    for entry in context["citationCatalog"]
        .as_array()
        .ok_or("missing compact citation catalog")?
    {
        let id = entry["citationId"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("missing compact citation ID")?;
        let source: crate::native::knowledge_distillation::SourceRef =
            serde_json::from_value(entry["sourceRef"].clone())
                .map_err(|_| "invalid compact citation source")?;
        if source.quote.trim().is_empty()
            || result
                .insert(id.into(), entry["sourceRef"].clone())
                .is_some()
        {
            return Err("invalid compact citation catalog entry".into());
        }
    }
    Ok(result)
}

pub(crate) fn wire_schema(id: PromptId, context: &Value, schema: &mut Value) -> Result<(), String> {
    let sources = catalogue(context)?;
    let mut definition = crate::agents::contracts::for_prompt(id)
        .output
        .schema_variants
        .get("compact_source_ref")
        .ok_or("missing compact citation schema")?
        .clone();
    if !sources.is_empty() {
        definition["properties"]["citationId"]["enum"] = json!(sources.keys().collect::<Vec<_>>());
    }
    schema["$defs"]["SourceRef"] = definition;
    if blocks_enabled(id, context) {
        let variants = &crate::agents::contracts::for_prompt(id)
            .output
            .schema_variants;
        schema["$defs"]["ClaimBinding"] = variants
            .get("compact_claim_binding")
            .ok_or("missing compact claim schema")?
            .clone();
        // The standalone declared variant is self-contained; on the wire it
        // uses the same request-scoped source alias schema as other metadata.
        schema["$defs"]["ClaimBinding"]["properties"]["sourceRefs"]["items"] =
            json!({"$ref":"#/$defs/SourceRef"});
        let article = &mut schema["$defs"]["Article"];
        let properties = article["properties"]
            .as_object_mut()
            .ok_or("missing Knowledge article schema properties")?;
        properties
            .remove("bodyMarkdown")
            .ok_or("missing canonical article body")?;
        properties.insert(
            "bodyBlocks".into(),
            variants
                .get("compact_body_blocks")
                .ok_or("missing compact article schema")?
                .clone(),
        );
        let required = article["required"]
            .as_array_mut()
            .ok_or("missing Knowledge article required fields")?;
        let field = required
            .iter_mut()
            .find(|field| **field == "bodyMarkdown")
            .ok_or("missing required Knowledge article body")?;
        *field = json!("bodyBlocks");
    }
    if context["finalityPreconditions"]["canonicalCompletionSnapshotCurrent"] == false {
        // This restriction matches the existing native finality contract
        // for this exact snapshot. It cannot authorize a decision.
        schema["$defs"]["Article"]["properties"]["finalOutcomes"]["maxItems"] = json!(0);
        schema["$defs"]["Article"]["properties"]["type"]["enum"] =
            json!(["concept", "guide", "research_result"]);
    }
    Ok(())
}

/// Restore the exact model-authored Markdown and canonical claim locators.
/// Indexes refer only to the same response's exact body fragments; there is
/// no source inference, parsing, normalization or semantic text generation.
fn restore_blocks(context: &Value, output: &mut Value) -> Result<(), String> {
    let mut schema = super::structured_output::schema(PromptId::KnowledgeDraft, context)?;
    wire_schema(PromptId::KnowledgeDraft, context, &mut schema)?;
    let article = output["article"]
        .as_object_mut()
        .ok_or("invalid Knowledge blocks article")?;
    if article.contains_key("bodyMarkdown") {
        return Err("compact article cannot contain canonical bodyMarkdown".into());
    }
    let blocks = article
        .remove("bodyBlocks")
        .ok_or("missing compact article bodyBlocks")?;
    super::structured_output::validate_shape(
        &schema,
        &schema["$defs"]["Article"]["properties"]["bodyBlocks"],
        &blocks,
        ".article.bodyBlocks",
        false,
    )?;
    let blocks: Vec<&str> = blocks
        .as_array()
        .ok_or("invalid compact article bodyBlocks")?
        .iter()
        .map(|part| part.as_str().ok_or("invalid compact article fragment"))
        .collect::<Result<_, _>>()?;
    if blocks.is_empty() || blocks.iter().any(|part| part.is_empty()) {
        return Err("compact article requires nonempty body fragments".into());
    }
    let body = blocks.concat();
    if body.trim().is_empty() {
        return Err("compact article cannot be empty".into());
    }
    if let Some(claims) = article.get_mut("claimBindings") {
        let claims = claims
            .as_array_mut()
            .ok_or("invalid compact claimBindings")?;
        for (index, claim) in claims.iter_mut().enumerate() {
            super::structured_output::validate_shape(
                &schema,
                &schema["$defs"]["ClaimBinding"],
                claim,
                &format!(".article.claimBindings[{index}]"),
                false,
            )?;
            let locator = if let Some(number) = claim["bodyLocator"].as_u64() {
                let block_index = usize::try_from(number)
                    .map_err(|_| "invalid compact claim body block index")?;
                blocks
                    .get(block_index)
                    .ok_or("unknown compact claim body block index")?
                    .to_string()
            } else {
                claim["bodyLocator"]
                    .as_str()
                    .ok_or("invalid compact claim body locator")?
                    .to_owned()
            };
            if claim["statement"].is_null() {
                if locator.trim().is_empty() {
                    return Err("compact claim cannot copy an empty locator".into());
                }
                claim["statement"] = json!(locator);
            }
            claim["bodyLocator"] = json!(locator);
        }
    }
    article.insert("bodyMarkdown".into(), json!(body));
    Ok(())
}

pub(crate) fn restore(context: &Value, output: &mut Value) -> Result<(), String> {
    if blocks_enabled(PromptId::KnowledgeDraft, context) {
        restore_blocks(context, output)?;
    }
    let catalogue = catalogue(context)?;
    fn walk(value: &mut Value, catalogue: &BTreeMap<String, Value>) -> Result<(), String> {
        match value {
            Value::Object(fields) => {
                for (key, child) in fields {
                    if key == "sourceRefs" {
                        // Preserve existing optional metadata omission recovery.
                        if let Some(refs) = child.as_array_mut() {
                            for reference in refs {
                                let fields =
                                    reference.as_object().ok_or("invalid compact citation")?;
                                if fields.len() != 2 || !fields.contains_key("quote") {
                                    return Err(
                                        "compact citation requires citationId and quote".into()
                                    );
                                }
                                let id = reference["citationId"]
                                    .as_str()
                                    .ok_or("compact citation ID required")?;
                                let mut canonical = catalogue
                                    .get(id)
                                    .cloned()
                                    .ok_or("unknown compact citation ID")?;
                                if !reference["quote"].is_null() {
                                    let quote = reference["quote"]
                                        .as_str()
                                        .filter(|quote| !quote.trim().is_empty())
                                        .ok_or(
                                            "compact citation quote must be nonempty text or null",
                                        )?;
                                    if !canonical["quote"]
                                        .as_str()
                                        .is_some_and(|full| full.contains(quote))
                                    {
                                        return Err(
                                            "compact citation quote is absent from exact source"
                                                .into(),
                                        );
                                    }
                                    canonical["quote"] = json!(quote);
                                }
                                *reference = canonical;
                            }
                        }
                    } else {
                        walk(child, catalogue)?;
                    }
                }
            }
            Value::Array(items) => {
                for child in items {
                    walk(child, catalogue)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(output, &catalogue)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_citation_alias_reconstructs_exact_source_and_rejects_inventions() {
        let source = json!({"type":"task_work_log","id":"log","revision":"1","locator":"body","quote":"Recorded outcome and material limit."});
        let context = json!({"citationWireFormat":"catalog_id_v1","citationCatalog":[{"citationId":"C1","sourceRef":source}],
            "finalityPreconditions":{"canonicalCompletionSnapshotCurrent":false}});
        let mut schema = crate::workflow_foundation::structured_output::schema(
            PromptId::KnowledgeDraft,
            &context,
        )
        .unwrap();
        wire_schema(PromptId::KnowledgeDraft, &context, &mut schema).unwrap();
        assert_eq!(
            schema["$defs"]["SourceRef"]["properties"]["citationId"]["enum"],
            json!(["C1"])
        );
        assert_eq!(
            schema["$defs"]["Article"]["properties"]["finalOutcomes"]["maxItems"],
            0
        );
        assert_eq!(
            schema["$defs"]["Article"]["properties"]["type"]["enum"],
            json!(["concept", "guide", "research_result"])
        );
        let mut output = json!({"article":{"applicability":{"sourceRefs":[{"citationId":"C1","quote":null}]},
            "claimBindings":[{"sourceRefs":[{"citationId":"C1","quote":"material limit."}]}]}});
        restore(&context, &mut output).unwrap();
        assert_eq!(output["article"]["applicability"]["sourceRefs"][0], source);
        assert_eq!(
            output["article"]["claimBindings"][0]["sourceRefs"][0]["quote"],
            "material limit."
        );
        for invalid in [
            json!({"citationId":"C2","quote":null}),
            json!({"citationId":"C1","quote":"invented quote"}),
            json!({"citationId":"C1","quote":null,"sourceRef":source}),
            json!({"citationId":"C1"}),
        ] {
            let mut output = json!({"sourceRefs":[invalid]});
            assert!(restore(&context, &mut output).is_err());
        }
    }
    #[test]
    fn blocks_transport_preserves_exact_article_and_claim_bindings() {
        let source = json!({"type":"task_work_log","id":"log","revision":"1","locator":"body","quote":"Approved plan, 실행하지 않았다."});
        let context = json!({
            "citationWireFormat":"catalog_id_v1",
            "articleWireFormat":"body_blocks_v1",
            "citationCatalog":[{"citationId":"C1","sourceRef":source}],
            "finalityPreconditions":{"canonicalCompletionSnapshotCurrent":false}
        });
        let parts = [
            "## Plan\n\n",
            "승인했지만 실행하지 않았다.",
            "\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![diagram](image:original)",
        ];
        let mut wire = json!({"article":{
            "bodyBlocks":parts,
            "claimBindings":[
                {"claimId":"recorded","bodyLocator":1,"statement":"Approved plan, 실행하지 않았다.","epistemicState":"reported","sourceRefs":[{"citationId":"C1","quote":null}]},
                {"claimId":"paraphrase","bodyLocator":1,"statement":null,"epistemicState":"reported","sourceRefs":[{"citationId":"C1","quote":"실행하지 않았다."}]},
                {"claimId":"span","bodyLocator":"Plan\n\n승인했지만 실행하지 않았다.","statement":"A broader span","epistemicState":"reported","sourceRefs":[]}
            ],
            "type":"concept","title":"Plan","applicability":{"summary":"","conditions":[],"exclusions":[],"helpsWith":[],"representativeQuestions":[],"sourceRefs":[]},"assumptionBindings":[],"finalOutcomes":[],"imageDecisions":[{"imageRef":"image:original","disposition":"preserve_visual","rationale":"Original diagram","bodyLocator":""}]
        },"ideas":[],"qualityFindings":[]});
        let original = wire.clone();
        let mut schema =
            super::super::structured_output::schema(PromptId::KnowledgeDraft, &context).unwrap();
        wire_schema(PromptId::KnowledgeDraft, &context, &mut schema).unwrap();
        assert!(schema["$defs"]["Article"]["properties"]
            .get("bodyMarkdown")
            .is_none());
        assert!(schema["$defs"]["Article"]["required"]
            .as_array()
            .unwrap()
            .contains(&json!("bodyBlocks")));
        super::super::structured_output::validate_shape(&schema, &schema, &wire, ".", false)
            .unwrap();
        restore(&context, &mut wire).unwrap();
        assert_eq!(wire["article"]["bodyMarkdown"], parts.concat());
        assert!(wire["article"].get("bodyBlocks").is_none());
        assert_eq!(wire["article"]["claimBindings"][0]["bodyLocator"], parts[1]);
        assert_eq!(
            wire["article"]["claimBindings"][0]["statement"],
            "Approved plan, 실행하지 않았다."
        );
        assert_eq!(wire["article"]["claimBindings"][0]["sourceRefs"][0], source);
        assert_eq!(wire["article"]["claimBindings"][1]["statement"], parts[1]);
        assert_eq!(
            wire["article"]["claimBindings"][1]["sourceRefs"][0]["quote"],
            "실행하지 않았다."
        );
        assert_eq!(
            wire["article"]["claimBindings"][2]["bodyLocator"],
            original["article"]["claimBindings"][2]["bodyLocator"]
        );
        assert_eq!(
            wire["article"]["imageDecisions"],
            original["article"]["imageDecisions"]
        );
        let canonical =
            super::super::structured_output::schema(PromptId::KnowledgeDraft, &context).unwrap();
        super::super::structured_output::validate_shape(&canonical, &canonical, &wire, ".", false)
            .unwrap();
        // Every malformed locator, invented quote or duplicate body must fail
        // before the existing native evidence validator receives the result.
        for invalid in [json!(-1), json!(3), json!(true), json!(null)] {
            let mut candidate = original.clone();
            candidate["article"]["claimBindings"][0]["bodyLocator"] = invalid;
            assert!(restore(&context, &mut candidate).is_err());
        }
        let mut duplicate = original.clone();
        duplicate["article"]["bodyMarkdown"] = json!("Other body");
        assert!(restore(&context, &mut duplicate).is_err());
        let mut blank = original.clone();
        blank["article"]["bodyBlocks"] = json!(["", " "]);
        assert!(restore(&context, &mut blank).is_err());
        let mut bad_quote = original.clone();
        bad_quote["article"]["claimBindings"][0]["sourceRefs"][0]["quote"] = json!("Invented");
        assert!(restore(&context, &mut bad_quote).is_err());
        let mut missing = original;
        missing["article"]["claimBindings"][1]["bodyLocator"] = json!("");
        assert!(restore(&context, &mut missing).is_err());
    }
}
