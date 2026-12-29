//! Reversible compact preview representation. Canonical content and source
//! membership remain the existing finalizer contract.
use super::PromptId;
use serde_json::{json, Value};

pub(super) const INSTRUCTION: &str = "\nCompact preview wire format (only overrides transport encoding): In claimSources use id for claimId, r for referenceId, and role as before. Keep id as the canonical preview field name followed by a colon and a short unique suffix (example constraints:1). Assumption sourceClaimIds refer to these exact ids. Role should state the specific evidence relationship concisely, without quoting or restating the entire preview statement. If no optional investigation is needed, return optionalInvestigation:null rather than a false explanation and empty metadata; otherwise use the complete existing object. Keep all substantive details, exact constraints, source bindings and independently verifiable outcomes. Use each material detail once in its most relevant preview field, rather than paraphrasing it in another field. Do not shorten, truncate or omit meaningful content to save tokens.";
pub(super) fn enabled(id: PromptId, context: &Value) -> bool {
    id == PromptId::WorkPreviewFinalizer && matches!(context["previewWireFormat"].as_str(), Some("compact_v1" | "compact_facts_v2"))
}

pub(super) fn instruction(context: &Value) -> String {
    if context["previewWireFormat"] == "compact_facts_v2" {
        format!("{INSTRUCTION}\n{}", include_str!("../../../agents/reference_aware_preview_compact_facts_workflow/transport.md"))
    } else { INSTRUCTION.into() }
}

pub(super) fn wire_schema(schema: &mut Value) -> Result<(), String> {
    let claims = &mut schema["properties"]["claimSources"]["items"];
    let props = claims["properties"].as_object_mut().ok_or("missing preview claim schema")?;
    for (canonical, short) in [("claimId", "id"), ("referenceId", "r")] {
        let value = props.remove(canonical).ok_or("missing canonical preview claim field")?;
        props.insert(short.into(), value);
    }
    let required = claims["required"].as_array_mut().ok_or("missing preview claim required fields")?;
    for field in required {
        match field.as_str() {
            Some("claimId") => *field = json!("id"),
            Some("referenceId") => *field = json!("r"),
            _ => {}
        }
    }
    let optional = &mut schema["properties"]["optionalInvestigation"];
    let full = optional.clone();
    *optional = json!({"anyOf":[{"type":"null"},full]});
    Ok(())
}

pub(super) fn restore(output: &mut Value) -> Result<(), String> {
    let claims = output["claimSources"].as_array_mut().ok_or("missing compact preview claims")?;
    for claim in claims {
        let fields = claim.as_object_mut().ok_or("invalid compact preview claim")?;
        for (short, canonical) in [("id", "claimId"), ("r", "referenceId")] {
            let value = fields.remove(short).ok_or("missing compact preview claim field")?;
            if fields.insert(canonical.into(), value).is_some() { return Err("duplicate compact preview claim field".into()); }
        }
    }
    if output.get("optionalInvestigation").is_some_and(Value::is_null) {
        output["optionalInvestigation"] = json!({"needed":false,"reason":"No optional investigation requested","queries":[],"aspects":[],"filters":{"informationTypes":[],"statuses":[]},"requery":null});
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workflow_foundation::structured_output;
    #[test]
    fn compact_preview_restores_canonical_claim_and_no_investigation() {
        let context = json!({"previewWireFormat":"compact_v1","references":[{"referenceId":"R1","documentId":"doc","documentVersion":"v1","section":"approval"}]});
        let base = json!({"preview":{"title":"Plan","description":"Detailed plan","goal":"Plan safely","background":"","scope":"","nonGoals":"","constraints":["Written approval"],"completionCriteria":[],"initialApproach":[],"assumptions":[]},"claimSources":[{"id":"constraints:1","r":"R1","role":"Written approval required"}],"optionalInvestigation":null});
        let payload = |output: &Value| json!({"choices":[{"message":{"content":output.to_string()}}]});
        let restored = structured_output::parse_completion(PromptId::WorkPreviewFinalizer,&context,&payload(&base)).unwrap();
        assert_eq!(restored["preview"],base["preview"]);
        assert_eq!(restored["claimSources"],json!([{"claimId":"constraints:1","documentId":"doc","documentVersion":"v1","section":"approval","role":"Written approval required"}]));
        assert_eq!(restored["optionalInvestigation"]["needed"],false);
        let mut bad = base.clone(); bad["claimSources"][0]["r"] = json!("R2");
        assert!(structured_output::parse_completion(PromptId::WorkPreviewFinalizer,&context,&payload(&bad)).is_err());
        let mut bad = base.clone(); bad["claimSources"][0]["referenceId"] = json!("R1");
        assert!(structured_output::parse_completion(PromptId::WorkPreviewFinalizer,&context,&payload(&bad)).is_err());
        let mut bad = base.clone(); bad.as_object_mut().unwrap().remove("optionalInvestigation");
        assert!(structured_output::parse_completion(PromptId::WorkPreviewFinalizer,&context,&payload(&bad)).is_err());
        let mut ordinary = context.clone(); ordinary.as_object_mut().unwrap().remove("previewWireFormat");
        assert!(structured_output::parse_completion(PromptId::WorkPreviewFinalizer,&ordinary,&payload(&base)).is_err());
    }
}
