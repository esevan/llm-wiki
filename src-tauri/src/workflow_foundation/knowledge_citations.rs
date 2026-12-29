//! Compact, lossless Knowledge citation transport. Canonical SourceRef remains
//! unchanged; aliases are scoped to this request and expanded before the
//! existing schema, exact source binding and semantic domain validators.
use super::PromptId;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(crate) const WIRE_INSTRUCTION: &str = "\nCompact citation wire format: every sourceRefs entry must use only citationId and quote. Copy the exact citationId from citationCatalog. Set quote:null to copy that entry's full exact sourceRef quote, or quote to a nonempty continuous exact substring when a shorter citation is necessary. The controller restores the full canonical SourceRef. Never invent an ID or quote. This encoding changes only metadata representation, not the requested article or supporting facts.";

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
    if context["finalityPreconditions"]["canonicalCompletionSnapshotCurrent"] == false {
        // This restriction matches the existing native finality contract
        // for this exact snapshot. It cannot authorize a decision.
        schema["$defs"]["Article"]["properties"]["finalOutcomes"]["maxItems"] = json!(0);
        schema["$defs"]["Article"]["properties"]["type"]["enum"] =
            json!(["concept", "guide", "research_result"]);
    }
    Ok(())
}

pub(crate) fn restore(context: &Value, output: &mut Value) -> Result<(), String> {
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
}
