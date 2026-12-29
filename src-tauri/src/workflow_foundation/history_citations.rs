//! Optional lossless History generation transport. Scoped source aliases
//! preserve exact source identity and quote. Dependency metadata is assembled
//! mechanically from the same edges used by native persistence, not by a model.
use super::{structured_output, PromptId};
use crate::application::task_distillation_service::{
    source_set_hash, DistillationInput, DistillationResult, ExactSource, SourceCitation,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(crate) const WIRE_INSTRUCTION: &str = "\nHistory citation wire format: every citation must use only sourceAlias and quote. Copy sourceAlias from the exact primarySource or sources entry in distillationInput. quote must be an exact nonempty contiguous source substring; null copies the complete source excerpt ONLY for a source without omission. No invented ID, quote, evidence or confidence. This changes only citation encoding. Return all semantic claims, graph changes, completion, workLogView and warnings requested by the original contract. Do NOT return dependencies: the controller constructs that canonical field mechanically from the same exact citations and claim/relationship IDs already used by the native dependency index. This overrides the dependencies entry in the top-level required output list only.";

pub(crate) fn enabled(id: PromptId, context: &Value) -> bool {
    id == PromptId::RunReportDistillation && context["historyWireFormat"] == "source_alias_v1"
}

fn manifest(context: &Value) -> Result<DistillationInput, String> {
    let input: DistillationInput = serde_json::from_value(context["distillationInput"].clone())
        .map_err(|e| format!("invalid History alias manifest: {e}"))?;
    if source_set_hash(input.primary_source.as_ref(), &input.sources) != input.source_set_hash {
        return Err("History alias source hash mismatch".into());
    }
    Ok(input)
}

/// The durable job's original manifest is not modified. Its provider context
/// keeps every original field and fact; only per-source alias labels are added.
pub(crate) fn prepare_context(context: &mut Value) -> Result<(), String> {
    let input = manifest(context)?;
    if input.primary_source.is_none() {
        return Err("History alias primary source unavailable".into());
    }
    let source = &mut context["distillationInput"];
    source["primarySource"]["sourceAlias"] = json!("S1");
    let sources = source["sources"]
        .as_array_mut()
        .ok_or("History alias sources unavailable")?;
    for (index, entry) in sources.iter_mut().enumerate() {
        entry["sourceAlias"] = json!(format!("S{}", index + 2));
    }
    context["historyWireFormat"] = json!("source_alias_v1");
    catalogue(context)?;
    Ok(())
}

/// Reconstitute exact source identities from the immutable request. The alias
/// itself never becomes a durable source or an authority to mutate the graph.
fn catalogue(context: &Value) -> Result<BTreeMap<String, ExactSource>, String> {
    let input = manifest(context)?;
    let source = &context["distillationInput"];
    let raw = std::iter::once(&source["primarySource"]).chain(
        source["sources"]
            .as_array()
            .ok_or("History alias sources unavailable")?
            .iter(),
    );
    let sources = input.primary_source.into_iter().chain(input.sources);
    let mut result = BTreeMap::new();
    let mut identity = BTreeMap::new();
    for (index, (entry, source)) in raw.zip(sources).enumerate() {
        let alias = format!("S{}", index + 1);
        if entry["sourceAlias"].as_str() != Some(alias.as_str()) {
            return Err("invalid History source alias assignment".into());
        }
        let key = (
            source.source_type.clone(),
            source.id.clone(),
            source.revision.clone(),
            source.locator.clone(),
        );
        if let Some(previous) = identity.insert(key, source.clone()) {
            if previous != source {
                return Err("conflicting History source identity".into());
            }
        }
        result.insert(alias, source);
    }
    if result.is_empty() {
        return Err("History alias catalogue is empty".into());
    }
    Ok(result)
}

pub(crate) fn wire_schema(id: PromptId, context: &Value, schema: &mut Value) -> Result<(), String> {
    let sources = catalogue(context)?;
    let mut compact = crate::agents::contracts::for_prompt(id)
        .output
        .schema_variants
        .get("compact_history_citation")
        .ok_or("missing compact History citation schema")?
        .clone();
    compact["properties"]["sourceAlias"]["enum"] = json!(sources.keys().collect::<Vec<_>>());
    schema["$defs"]["SourceCitation"] = compact;
    schema["$defs"]
        .as_object_mut()
        .ok_or("History schema definitions missing")?
        .remove("SourceDependency")
        .ok_or("History dependency definition missing")?;
    schema["properties"]
        .as_object_mut()
        .ok_or("History schema properties missing")?
        .remove("dependencies")
        .ok_or("History dependency field missing")?;
    let required = schema["required"]
        .as_array_mut()
        .ok_or("History required fields missing")?;
    let count = required.len();
    required.retain(|field| field != "dependencies");
    if required.len() + 1 != count {
        return Err("History required dependencies field missing".into());
    }
    Ok(())
}

pub(crate) fn restore(context: &Value, result: &mut Value) -> Result<(), String> {
    let sources = catalogue(context)?;
    let mut wire = structured_output::schema(PromptId::RunReportDistillation, context)?;
    wire_schema(PromptId::RunReportDistillation, context, &mut wire)?;
    // Strict wire check before expansion. Arbitrary objects cannot be mistaken
    // for citations and unrequested dependency claims cannot enter the result.
    structured_output::validate_shape(&wire, &wire, result, "", false)?;
    fn walk(value: &mut Value, sources: &BTreeMap<String, ExactSource>) -> Result<(), String> {
        match value {
            Value::Object(fields) if fields.contains_key("sourceAlias") => {
                let alias = fields["sourceAlias"]
                    .as_str()
                    .ok_or("invalid History citation alias")?;
                let source = sources.get(alias).ok_or("unknown History citation alias")?;
                let quote = match fields.get("quote") {
                    Some(Value::Null) if source.omission.is_none() => source.excerpt.clone(),
                    Some(Value::String(text)) => text.clone(),
                    _ => return Err("History citation requires an exact retained quote".into()),
                };
                if quote.trim().is_empty()
                    || quote.contains("source characters omitted")
                    || !source.excerpt.contains(quote.trim())
                {
                    return Err("History citation quote is absent from exact source".into());
                }
                *value = serde_json::to_value(SourceCitation {
                    source_type: source.source_type.clone(),
                    id: source.id.clone(),
                    revision: source.revision.clone(),
                    locator: source.locator.clone(),
                    quote,
                })
                .map_err(|e| e.to_string())?;
            }
            Value::Object(fields) => {
                for child in fields.values_mut() {
                    walk(child, sources)?;
                }
            }
            Value::Array(values) => {
                for child in values {
                    walk(child, sources)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(result, &sources)?;
    // Canonical shape validator sees the required field; actual metadata is
    // reconstructed after the existing dynamic target-revision decoder.
    result["dependencies"] = json!([]);
    Ok(())
}

pub(crate) fn restore_dependencies(result: &mut Value) -> Result<(), String> {
    let decoded: DistillationResult = serde_json::from_value(result.clone())
        .map_err(|e| format!("invalid History dependency assembly: {e}"))?;
    result["dependencies"] = serde_json::to_value(
        crate::native::task_distillation::canonical_dependency_metadata(&decoded),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::task_distillation_service::{
        build_run_input, content_hash, validate_result, DistillationOwner, SourceOmission,
    };

    fn context() -> Value {
        let evidence = "Quote B $195; availability pending.";
        let input = build_run_input(
            DistillationOwner {
                task_id: "task".into(),
                task_revision: 1,
                run_id: Some("run".into()),
                run_revision: Some(2),
                work_log_entry_id: Some("entry".into()),
            },
            Some("Drafted comparison. 주문하지 않았다."),
            None,
            [ExactSource {
                source_type: "run_completed_item".into(),
                id: "check".into(),
                revision: content_hash(evidence),
                locator: "body".into(),
                content_hash: content_hash(evidence),
                role: "corroborates".into(),
                evidence_state: "observed_exit".into(),
                omission: None,
                subject: Some("check quote".into()),
                excerpt: evidence.into(),
            }],
            0,
            "en",
        )
        .unwrap();
        let mut context = json!({"distillationInput":input,"existingSemanticGraph":null,"readOnlySemanticGraph":null});
        let original = context.clone();
        prepare_context(&mut context).unwrap();
        // Only presentation labels change; original manifest including every
        // field, chronology and source hash remains deserializably identical.
        assert_eq!(manifest(&context).unwrap(), manifest(&original).unwrap());
        context
    }

    fn output() -> Value {
        json!({"claims":[
            {"id":"c1","kind":"result","statement":"Drafted a comparison without ordering.",
             "actor":"ai","epistemicState":"performed","status":"current","topicKey":null,
             "sources":[{"sourceAlias":"S1","quote":null}], "contradictedBy":[]},
            {"id":"c2","kind":"result","statement":"Quote B's availability is pending.",
             "actor":"ai","epistemicState":"observed","status":"current","topicKey":null,
             "sources":[{"sourceAlias":"S2","quote":"availability pending."}], "contradictedBy":[]}
            ],
            "nodeChanges":[],"relationshipChanges":[],"topicStates":[],"completionSnapshots":[],
            "workLogView":{"sections":[{"kind":"outcome","claimIds":["c1"]},{"kind":"unresolved","claimIds":["c2"]}]},
            "warnings":[]})
    }

    fn parse(context: &Value, output: &Value) -> Result<Value, String> {
        structured_output::parse_completion(
            PromptId::RunReportDistillation,
            context,
            &json!({"choices":[{"finish_reason":"stop","message":{"content":output.to_string()}}]}),
        )
    }

    #[test]
    fn aliases_restore_original_sources_and_native_dependencies() {
        let context = context();
        let wire = output();
        let decoded = parse(&context, &wire).unwrap();
        assert_eq!(
            decoded["claims"][0]["sources"][0],
            json!({
                "type":"run_final_report","id":"run","revision":"2","locator":"final_report",
                "quote":"Drafted comparison. 주문하지 않았다."
            })
        );
        assert_eq!(
            decoded["claims"][1]["sources"][0]["revision"],
            content_hash("Quote B $195; availability pending.")
        );
        assert_eq!(
            decoded["claims"][1]["sources"][0]["quote"],
            "availability pending."
        );
        assert_eq!(decoded["workLogView"], wire["workLogView"]);
        assert_eq!(
            decoded["dependencies"],
            json!([
                {"source":decoded["claims"][0]["sources"][0],"claimIds":["c1"],"relationshipIds":[]},
                {"source":decoded["claims"][1]["sources"][0],"claimIds":["c2"],"relationshipIds":[]}
            ])
        );
        let candidate: DistillationResult = serde_json::from_value(decoded.clone()).unwrap();
        validate_result(&manifest(&context).unwrap(), &candidate).unwrap();
        let mut candidate = candidate;
        // The alias can't promote an observed exit to verification.
        candidate.claims[1].epistemic_state = "verified".into();
        assert!(validate_result(&manifest(&context).unwrap(), &candidate).is_err());
        let default = structured_output::request_body(
            PromptId::RunReportDistillation,
            &json!({}),
            "model",
            json!("context"),
        )
        .unwrap();
        let experimental = structured_output::request_body(
            PromptId::RunReportDistillation,
            &context,
            "model",
            json!("context"),
        )
        .unwrap();
        assert!(default
            .pointer("/response_format/json_schema/schema/properties/dependencies")
            .is_some());
        assert!(experimental
            .pointer("/response_format/json_schema/schema/properties/dependencies")
            .is_none());
        assert_eq!(experimental.pointer("/response_format/json_schema/schema/$defs/SourceCitation/properties/sourceAlias/enum"),Some(&json!(["S1","S2"])));
    }

    #[test]
    fn alias_inventions_and_incomplete_evidence_remain_rejected() {
        let context = context();
        let result = output();
        for invalid in [
            json!({"sourceAlias":"S9","quote":null}),
            json!({"sourceAlias":"S1","quote":"invented"}),
            json!({"sourceAlias":"S1","quote":""}),
            json!({"sourceAlias":"S1","quote":null,"id":"another"}),
        ] {
            let mut candidate = result.clone();
            candidate["claims"][0]["sources"][0] = invalid;
            assert!(parse(&context, &candidate).is_err());
        }
        let mut candidate = result.clone();
        candidate["dependencies"] = json!([]);
        assert!(parse(&context, &candidate).is_err());
        let mut wrong = context.clone();
        wrong["distillationInput"]["primarySource"]["sourceAlias"] = json!("S2");
        assert!(parse(&wrong, &result).is_err());
        let mut stale = context.clone();
        stale["distillationInput"]["sourceSetHash"] = json!("not-current");
        assert!(parse(&stale, &result).is_err());

        let mut omitted = manifest(&context).unwrap();
        omitted.sources[0].omission = Some(SourceOmission {
            omitted_chars: 7,
            strategy: "head_and_tail".into(),
        });
        omitted.source_set_hash =
            source_set_hash(omitted.primary_source.as_ref(), &omitted.sources);
        let mut omitted_context = json!({"distillationInput":omitted});
        prepare_context(&mut omitted_context).unwrap();
        let mut candidate = result.clone();
        candidate["claims"][1]["sources"][0]["quote"] = Value::Null;
        assert!(parse(&omitted_context, &candidate).is_err());

        let mut invisible = result;
        invisible["workLogView"]["sections"] = json!([{"kind":"unresolved","claimIds":["c2"]}]);
        let decoded = parse(&context, &invisible).unwrap();
        assert!(validate_result(
            &manifest(&context).unwrap(),
            &serde_json::from_value(decoded).unwrap()
        )
        .is_err());
    }

    #[test]
    fn assembly_preserves_all_native_dependency_edge_kinds() {
        let ctx = context();
        let mut result = output();
        let s1 = json!({"sourceAlias":"S1","quote":null});
        let s2 = json!({"sourceAlias":"S2","quote":"availability pending."});
        result["claims"][0]["contradictedBy"] = json!([s2]);
        result["nodeChanges"] = json!([{"action":"add","candidateId":"n1","claimIds":["c1"],"targetIds":[],
            "expectedTargetRevisions":{},"sources":[s1],"detail":{"before":null,"after":null,
            "reason":null,"result":null,"currentStatus":"attempted","evidenceClaimIds":[],"links":[s2]}}]);
        result["relationshipChanges"] = json!([{"id":"r1","kind":"supports","from":"n1","to":"n2","reason":null,"sources":[s2]}]);
        result["topicStates"] = json!([{"topicKey":"t1","status":"unresolved","currentNodeId":null,"replacementNodeId":null,"sources":[s1]}]);
        result["completionSnapshots"] = json!([{"id":"snapshot","completionId":"completion","completionRevision":"1","status":"current","claimIds":["c2"],"unresolved":[],"verificationState":"recorded","sources":[s2]}]);
        // Structural reconstruction only; native semantic validation rejects
        // the deliberately invalid completion and contradiction authority.
        let decoded = parse(&ctx, &result).unwrap();
        let deps = decoded["dependencies"].as_array().unwrap();
        assert_eq!(deps.len(), 8);
        for (item, (source, claim, relationship)) in deps.iter().zip([
            ("run", "c1", ""),
            ("check", "c1", ""),
            ("check", "c2", ""),
            ("run", "c1", ""),
            ("check", "c1", ""),
            ("check", "", "r1"),
            ("run", "", ""),
            ("check", "c2", ""),
        ]) {
            assert_eq!(item["source"]["id"], source);
            let claim_ids = if claim.is_empty() {
                json!([])
            } else {
                json!([claim])
            };
            let relationship_ids = if relationship.is_empty() {
                json!([])
            } else {
                json!([relationship])
            };
            assert_eq!(item["claimIds"], claim_ids);
            assert_eq!(item["relationshipIds"], relationship_ids);
        }
        let candidate: DistillationResult = serde_json::from_value(decoded).unwrap();
        assert!(validate_result(&manifest(&ctx).unwrap(), &candidate).is_err());
    }
}
