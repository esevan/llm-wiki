//! Explicit nullable no-op decisions for the opt-in fused turn transport.
use super::PromptId;
use serde_json::{json, Value};

pub(super) const INSTRUCTION: &str = include_str!("../../../agents/refinement_turn_compact_workflow/transport.md");
pub(super) fn enabled(id: PromptId, context: &Value) -> bool {
    id == PromptId::WorkPreviewTurnFast && context["fusedWireFormat"] == "compact_intents_v1"
}
fn nullable(schema: &mut Value) -> Result<(), String> {
    if !schema.is_object() { return Err("missing canonical intent schema".into()); }
    let full=schema.clone(); *schema=json!({"anyOf":[{"type":"null"},full]}); Ok(())
}
pub(super) fn wire_schema(schema: &mut Value) -> Result<(), String> {
    let decision=&mut schema["properties"]["decision"]["properties"];
    nullable(&mut decision["retrieval"])?;
    nullable(&mut decision["candidate"]["anyOf"][0]["properties"]["optionalInvestigation"])?;
    Ok(())
}
fn no_intent(reason: &str) -> Value {
    json!({"needed":false,"reason":reason,"queries":[],"aspects":[],"filters":{"informationTypes":[],"statuses":[]},"requery":null})
}
pub(super) fn restore(output: &mut Value) -> Result<(),String> {
    let decision=output.get_mut("decision").and_then(Value::as_object_mut).ok_or("missing compact fused decision")?;
    if decision.get("retrieval").is_some_and(Value::is_null) {
        decision.insert("retrieval".into(),no_intent("Model selected no evidence retrieval"));
    }
    if let Some(candidate)=decision.get_mut("candidate").and_then(Value::as_object_mut) {
        if candidate.get("optionalInvestigation").is_some_and(Value::is_null) {
            candidate.insert("optionalInvestigation".into(),no_intent("No optional investigation requested"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workflow_foundation::{structured_output, validate_prompt_output};
    #[test]
    fn explicit_null_fused_intents_restore_without_accepting_missing_fields() {
        let ctx=json!({"fusedWireFormat":"compact_intents_v1"});
        let result=json!({"message":"I will revise the plan.","usedFindingIds":[],"decision":{"retrieval":null,"candidate":{"preview":{"title":"Plan","description":"Retain explicit limits","goal":"Plan safely","background":"","scope":"","nonGoals":"","constraints":["Written approval"],"completionCriteria":[],"initialApproach":[],"assumptions":[]},"claimSources":[],"optionalInvestigation":null}}});
        let envelope=|v:&Value|json!({"choices":[{"message":{"content":v.to_string()}}]});
        let restored=structured_output::parse_completion(PromptId::WorkPreviewTurnFast,&ctx,&envelope(&result)).unwrap();
        validate_prompt_output(PromptId::WorkPreviewTurnFast,&restored).unwrap();
        assert_eq!(restored["decision"]["retrieval"]["needed"],false);
        assert_eq!(restored["decision"]["candidate"]["optionalInvestigation"]["needed"],false);
        assert_eq!(restored["decision"]["candidate"]["preview"],result["decision"]["candidate"]["preview"]);
        let mut missing=result.clone(); missing["decision"].as_object_mut().unwrap().remove("retrieval");
        assert!(structured_output::parse_completion(PromptId::WorkPreviewTurnFast,&ctx,&envelope(&missing)).is_err());
        assert!(structured_output::parse_completion(PromptId::WorkPreviewTurnFast,&Value::Null,&envelope(&result)).is_err());
        let mut needed=result.clone();needed["decision"]["retrieval"]=json!({"needed":true,"reason":"Need exact source","queries":["approval"],"aspects":["decision"],"filters":{"informationTypes":[],"statuses":[]},"requery":null});needed["decision"]["candidate"]=Value::Null;
        let restored=structured_output::parse_completion(PromptId::WorkPreviewTurnFast,&ctx,&envelope(&needed)).unwrap();
        validate_prompt_output(PromptId::WorkPreviewTurnFast,&restored).unwrap();
        assert_eq!(restored["decision"],needed["decision"]);
    }
}
