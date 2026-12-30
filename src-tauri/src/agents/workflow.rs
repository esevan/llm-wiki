//! A bounded declarative workflow runner. Declarations select agents and the
//! native handlers that a calling domain explicitly allows. A declaration
//! cannot introduce executable code or bypass native persistence/validation.
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Ordinary discrete provider request preferences. No model substitutions,
/// arbitrary request fields, unconstrained budgets or disable-thinking value.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReasoningEffort {
    Low,
    Medium,
    High,
}

#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransportOptions {
    #[serde(default)]
    pub reasoning_effort: Option<ReasoningEffort>,
}

/// Repeated tool use is bounded separately from the acyclic step graph.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopPolicy {
    pub until: LoopEnd,
    pub max_rounds: usize,
    pub max_tool_calls: usize,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopEnd { FinalAnswer }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Workflow {
    pub id: String,
    pub version: u32,
    #[serde(rename = "type")]
    kind: super::AgentKind,
    pub contract: String,
    pub contract_version: u32,
    steps: Vec<Step>,
    #[serde(default)]
    pub subworkflows: BTreeMap<String, String>,
    #[serde(default)]
    pub feature: Option<String>,
    #[serde(default)]
    pub transport: TransportOptions,
    #[serde(default, rename = "loop")]
    pub tool_loop: Option<LoopPolicy>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub id: String,
    // Outer Option distinguishes an omitted field from explicit YAML null.
    #[serde(default, deserialize_with = "present_agent")]
    agent: Option<Option<String>>,
    operation: Option<String>,
    pub native: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    pub when: Option<String>,
}

fn present_agent<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(deserializer).map(Some)
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

impl Workflow {
    /// Parse the workflow agent's manifest and sort its DAG deterministically.
    /// Declaration order is only the tie-breaker between ready nodes; edges may
    /// refer to nodes declared later. Reject missing, duplicate, self and cyclic
    /// edges before any native handler can run.
    pub(crate) fn manifest(declaration: &str) -> Result<Self, String> {
        let mut workflow: Self = serde_yaml::from_str(declaration)
            .map_err(|e| format!("invalid_workflow_declaration: {e}"))?;
        let contract = super::contracts::get(&workflow.contract, workflow.contract_version)?;
        if !identifier(&workflow.id)
            || workflow.kind != super::AgentKind::Workflow
            || (contract.output.format != super::ResponseKind::NativeWorkflow
                && workflow.feature.is_none())
            || workflow.feature.as_ref().is_some_and(|id| !identifier(id))
            || workflow.version == 0
            || workflow.steps.is_empty()
            || workflow.steps.len() > 64
            || workflow
                .subworkflows
                .iter()
                .any(|(operation, agent)| !identifier(operation) || !identifier(agent))
        {
            return Err("invalid_workflow_header".into());
        }
        // Only a single direct typed JSON-schema call can currently inherit
        // feature-level transport settings. Reject compound/native workflows
        // rather than accepting a declaration that would be silently ignored.
        if workflow.transport.reasoning_effort.is_some()
            && ((contract.output.format != super::ResponseKind::JsonSchema && !(contract.output.format == super::ResponseKind::JsonObject && workflow.tool_loop.is_some()))
                || workflow.steps.len() != 1
                || !workflow.subworkflows.is_empty()
                || !matches!(&workflow.steps[0].agent, Some(Some(_)))
                || workflow.steps[0].when.is_some()
                || !workflow.steps[0].depends_on.is_empty())
        {
            return Err("unsupported_workflow_transport: requires a single typed JSON-schema agent or declared tool loop".into());
        }
        if let Some(policy) = workflow.tool_loop {
            if !(2..=12).contains(&policy.max_rounds)
                || !(1..=24).contains(&policy.max_tool_calls)
                || contract.output.format != super::ResponseKind::JsonObject
                || workflow.steps.len() != 1
                || !workflow.subworkflows.is_empty()
                || workflow.steps[0].when.is_some()
                || !workflow.steps[0].depends_on.is_empty()
                || !matches!(&workflow.steps[0].agent, Some(Some(_)))
            { return Err("invalid_tool_loop: requires one JSON-object tool agent and bounded limits".into()); }
        }
        let mut ids = HashSet::new();
        for step in &workflow.steps {
            if !identifier(&step.id) || !ids.insert(step.id.clone()) {
                return Err(format!("invalid_workflow_step: {}", step.id));
            }
            match (&step.agent, &step.native, &step.operation) {
                (Some(Some(agent)), None, operation)
                    if identifier(agent) && operation.as_ref().is_none_or(|id| identifier(id)) => {}
                (Some(None), None, Some(operation))
                    if identifier(operation)
                        && super::contracts::all()
                            .get(operation)
                            .is_some_and(|contract| contract.disabled_output.is_some()) => {}
                (None, Some(native), None) if identifier(native) => {}
                _ => return Err(format!("invalid_workflow_handler: {}", step.id)),
            }
        }
        for step in &workflow.steps {
            let mut dependencies = HashSet::new();
            if step.depends_on.iter().any(|dependency| {
                dependency == &step.id
                    || !ids.contains(dependency)
                    || !dependencies.insert(dependency)
            }) {
                return Err(format!("invalid_workflow_dependency: {}", step.id));
            }
        }
        let mut pending = std::mem::take(&mut workflow.steps);
        let mut resolved = HashSet::new();
        while !pending.is_empty() {
            let position = pending
                .iter()
                .position(|step| {
                    step.depends_on
                        .iter()
                        .all(|dependency| resolved.contains(dependency))
                })
                .ok_or("workflow_dependency_cycle")?;
            let step = pending.remove(position);
            resolved.insert(step.id.clone());
            workflow.steps.push(step);
        }
        Ok(workflow)
    }

    /// Domain-owned native handlers and condition names are capability
    /// allowlists; declarations cannot introduce code or bypass validation.
    /// A skipped conditional step is evaluated as skipped before its successors.
    pub(crate) fn parse_for(
        declaration: &str,
        allowed_native: &[&str],
        allowed_flags: &[&str],
    ) -> Result<Self, String> {
        let workflow = Self::manifest(declaration)?;
        for step in &workflow.steps {
            match (&step.agent, &step.native, &step.operation) {
                (Some(Some(agent)), None, operation)
                    if super::instructions(agent).is_ok()
                        && operation.as_ref().is_none_or(|operation| {
                            super::agent_contract(agent)
                                .is_ok_and(|(actual, _, _)| actual == operation)
                        }) => {}
                (Some(None), None, Some(_)) => {} // Already checked the declared neutral contract.
                (None, Some(native), None) if allowed_native.contains(&native.as_str()) => {}
                _ => return Err(format!("invalid_workflow_handler: {}", step.id)),
            }
            if step
                .when
                .as_ref()
                .is_some_and(|flag| !allowed_flags.contains(&flag.as_str()))
            {
                return Err(format!("unknown_workflow_condition: {}", step.id));
            }
        }
        Ok(workflow)
    }

    pub(crate) fn steps(&self) -> &[Step] {
        &self.steps
    }
}

impl Step {
    pub(crate) fn operation_id(&self) -> Result<&str, String> {
        if let Some(operation) = &self.operation {
            return Ok(operation);
        }
        Ok(super::agent_contract(self.agent_id()?)?.0)
    }
    pub(crate) fn prompt_contract(&self) -> Result<crate::workflow_foundation::PromptId, String> {
        let operation = self.operation_id()?;
        let contract = super::contracts::all()
            .get(operation)
            .ok_or("unknown workflow operation")?;
        contract
            .output
            .schema_name
            .parse::<crate::workflow_foundation::PromptId>()
            .map_err(|e| e.to_string())
    }

    pub(crate) fn agent_id(&self) -> Result<&str, String> {
        self.agent
            .as_ref()
            .and_then(|agent| agent.as_deref())
            .ok_or_else(|| format!("workflow_agent_required: {}", self.id))
    }

    /// A disabled agent must carry the native stage's expected operation
    /// identity; never substitute another operation's neutral result.
    pub(crate) fn disabled_output(
        &self,
        expected: &str,
    ) -> Result<Option<serde_json::Value>, String> {
        if self.agent == Some(None) {
            if self.operation.as_deref() != Some(expected) {
                return Err(format!("workflow_disabled_operation_mismatch: {}", self.id));
            }
            let value = super::contracts::all()
                .get(expected)
                .and_then(|contract| contract.disabled_output.clone())
                .ok_or_else(|| format!("workflow_disabled_operation_required: {}", self.id))?;
            Ok(Some(value))
        } else {
            let agent = self.agent_id()?;
            if super::agent_contract(agent)?.0 != expected {
                return Err(format!("workflow_agent_operation_mismatch: {}", self.id));
            }
            Ok(None)
        }
    }

    pub(crate) fn native_id(&self) -> Result<&str, String> {
        self.native
            .as_deref()
            .ok_or_else(|| format!("workflow_native_required: {}", self.id))
    }

    /// Conditions must already have been established by the domain. Missing
    /// flags are configuration errors, never an implicit true/false.
    pub(crate) fn enabled(&self, flags: &HashMap<String, bool>) -> Result<bool, String> {
        match &self.when {
            None => Ok(true),
            Some(flag) => flags
                .get(flag)
                .copied()
                .ok_or_else(|| format!("unbound_workflow_condition: {flag}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_options_are_typed_and_only_admitted_on_single_structured_calls() {
        let graph = "id: example\ntype: workflow\nfeature: capture_intake\ncontract: capture_distillation\ncontract_version: 1\nversion: 1\ntransport:\n  reasoning_effort: low\nsteps:\n  - id: generate\n    agent: capture_distillation\n";
        let parsed = Workflow::manifest(graph).unwrap();
        assert_eq!(parsed.transport.reasoning_effort, Some(ReasoningEffort::Low));
        for malformed in [
            graph.replace("reasoning_effort: low", "reasoning_effort: none"),
            graph.replace("reasoning_effort: low", "reasoning_effort: 100"),
            graph.replace("reasoning_effort: low", "thinking_budget: 100"),
            graph.replace("reasoning_effort: low", "model: some-other-model"),
            graph.replace("    agent: capture_distillation", "    native: anything"),
            graph.replace("    agent: capture_distillation", "    agent: capture_distillation\n    when: eligible"),
            format!("{graph}  - id: another\n    agent: capture_distillation\n"),
            graph.replace("contract: capture_distillation", "contract: reference_aware_preview"),
        ] {
            assert!(Workflow::manifest(&malformed).is_err(), "accepted {malformed}");
        }
        let unchanged = Workflow::manifest(&graph.replace("transport:\n  reasoning_effort: low\n", "")).unwrap();
        assert_eq!(unchanged.transport, TransportOptions::default());
    }

    #[test]
    fn bounded_tool_loop_is_distinct_from_dag_cycles() {
        let graph=include_str!("../../../agents/wiki_chat_low_effort_workflow/agent.yaml");
        let workflow=Workflow::manifest(graph).unwrap();
        assert_eq!(workflow.tool_loop.unwrap().max_rounds,6);
        assert_eq!(workflow.tool_loop.unwrap().max_tool_calls,8);
        assert_eq!(workflow.transport.reasoning_effort,Some(ReasoningEffort::Low));
        for invalid in [
            graph.replace("max_rounds: 6","max_rounds: 0"),
            graph.replace("max_tool_calls: 8","max_tool_calls: 999"),
            graph.replace("until: final_answer","until: forever"),
            graph.replace("agent: wiki_chat","agent: wiki_chat\n    depends_on: [respond]"),
            graph.replace("agent: wiki_chat","agent: wiki_chat\n  - id: second\n    agent: wiki_chat"),
        ] {
            assert!(Workflow::manifest(&invalid).is_err());
        }
    }

    #[test]
    fn nullable_steps_require_explicit_null_and_a_safe_operation() {
        let graph = |entry: &str| {
            format!(
            "id: example\ntype: workflow\ncontract: report_task\ncontract_version: 1\nversion: 1\nsteps:\n  - id: verify\n{entry}"
        )
        };
        let workflow = Workflow::parse_for(
            &graph("    operation: report_verifier\n    agent: null"),
            &[],
            &[],
        )
        .unwrap();
        let step = &workflow.steps()[0];
        assert_eq!(
            step.disabled_output("report_verifier").unwrap(),
            Some(serde_json::json!({"confirmedClaimIds":[],"confirmedHeadingBlockIds":[]}))
        );
        assert!(step.disabled_output("report_polish").is_err());
        assert!(step.agent_id().is_err());
        for entry in [
            "    operation: report_verifier",
            "    agent: null",
            "    operation: report_writer\n    agent: null",
            "    operation: report_verifier\n    agent: null\n    native: verify",
            "    operation: report_polish\n    agent: report_verifier",
        ] {
            assert!(
                Workflow::parse_for(&graph(entry), &[], &[]).is_err(),
                "{entry}"
            );
        }
    }

    const VALID: &str = r#"
id: example
type: workflow
contract: reference_aware_preview
contract_version: 1
version: 1
steps:
  - id: plan
    agent: work_preview_planner
  - id: retrieve
    native: local_search
    depends_on: [plan]
  - id: finalize
    agent: work_preview_finalizer
    depends_on: [retrieve]
    when: has_evidence
"#;

    #[test]
    fn declaration_orders_steps_and_binds_conditions() {
        let flow = Workflow::parse_for(VALID, &["local_search"], &["has_evidence"]).unwrap();
        assert_eq!(flow.id, "example");
        assert_eq!(flow.version, 1);
        let steps = flow.steps();
        assert_eq!(steps[0].agent_id().unwrap(), "work_preview_planner");
        assert_eq!(steps[1].native_id().unwrap(), "local_search");
        assert_eq!(steps[2].agent_id().unwrap(), "work_preview_finalizer");
        assert!(steps[2].enabled(&HashMap::new()).is_err());
        assert!(!steps[2]
            .enabled(&HashMap::from([("has_evidence".into(), false)]))
            .unwrap());
        assert!(steps[2]
            .enabled(&HashMap::from([("has_evidence".into(), true)]))
            .unwrap());
    }

    #[test]
    fn dag_accepts_forward_edges_and_orders_dependencies_before_consumers() {
        let unordered = r#"
id: unordered
type: workflow
contract: reference_aware_preview
contract_version: 1
version: 1
steps:
  - id: finish
    agent: work_preview_finalizer
    depends_on: [plan, lookup]
  - id: lookup
    native: local_search
    depends_on: [plan]
  - id: independent
    agent: work_preview_planner
  - id: plan
    agent: work_preview_planner
"#;
        let flow = Workflow::parse_for(unordered, &["local_search"], &[]).unwrap();
        let ids: Vec<_> = flow.steps().iter().map(|step| step.id.as_str()).collect();
        assert_eq!(ids, ["independent", "plan", "lookup", "finish"]);
    }

    #[test]
    fn rejects_ambiguous_handlers_unbound_conditions_and_invalid_edges() {
        assert!(Workflow::parse_for(VALID, &[], &["has_evidence"]).is_err());
        assert!(Workflow::parse_for(VALID, &["local_search"], &[]).is_err());
        for invalid in [
            VALID.replace("depends_on: [plan]", "depends_on: [finalize]"),
            VALID.replace("depends_on: [plan]", "depends_on: [retrieve]"),
            VALID.replace("depends_on: [plan]", "depends_on: [missing]"),
            VALID.replace("contract_version: 1", "contract_version: 99"),
            VALID.replace("id: retrieve", "id: plan"),
            VALID.replace(
                "agent: work_preview_planner",
                "agent: work_preview_planner\n    native: local_search",
            ),
            VALID.replace("agent: work_preview_planner", "agent: ../outside"),
            VALID.replace("agent: work_preview_planner", "command: shell"),
            VALID.replace("depends_on: [retrieve]", "depends_on: [retrieve, retrieve]"),
        ] {
            assert!(Workflow::parse_for(&invalid, &["local_search"], &["has_evidence"]).is_err());
        }
    }
}
