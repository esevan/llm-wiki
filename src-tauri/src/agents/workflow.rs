//! A bounded declarative workflow runner. Declarations select agents and the
//! native handlers that a calling domain explicitly allows. A declaration
//! cannot introduce executable code or bypass native persistence/validation.
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Workflow {
    pub id: String,
    pub version: u32,
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub id: String,
    pub agent: Option<String>,
    pub native: Option<String>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    pub when: Option<String>,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

impl Workflow {
    /// A workflow is an ordered DAG; dependencies must refer to earlier
    /// declared steps. Native handlers and condition names are capability
    /// allowlists owned by the domain, not defined by the manifest itself.
    pub(crate) fn parse_for(
        declaration: &str,
        allowed_native: &[&str],
        allowed_flags: &[&str],
    ) -> Result<Self, String> {
        let workflow: Self = serde_yaml::from_str(declaration)
            .map_err(|e| format!("invalid_workflow_declaration: {e}"))?;
        if !identifier(&workflow.id)
            || workflow.version == 0
            || workflow.steps.is_empty()
            || workflow.steps.len() > 64
        {
            return Err("invalid_workflow_header".into());
        }
        let mut earlier = HashSet::new();
        for step in &workflow.steps {
            if !identifier(&step.id) || earlier.contains(step.id.as_str()) {
                return Err(format!("invalid_workflow_step: {}", step.id));
            }
            match (&step.agent, &step.native) {
                (Some(agent), None) if identifier(agent) && super::instructions(agent).is_ok() => {}
                (None, Some(native)) if allowed_native.contains(&native.as_str()) => {}
                _ => return Err(format!("invalid_workflow_handler: {}", step.id)),
            }
            if step
                .when
                .as_ref()
                .is_some_and(|flag| !allowed_flags.contains(&flag.as_str()))
            {
                return Err(format!("unknown_workflow_condition: {}", step.id));
            }
            let mut dependencies = HashSet::new();
            if step.depends_on.iter().any(|dependency| {
                !earlier.contains(dependency.as_str()) || !dependencies.insert(dependency.as_str())
            }) {
                return Err(format!("invalid_workflow_dependency: {}", step.id));
            }
            earlier.insert(step.id.as_str());
        }
        Ok(workflow)
    }

    pub(crate) fn steps(&self) -> &[Step] {
        &self.steps
    }
}

impl Step {
    pub(crate) fn agent_id(&self) -> Result<&str, String> {
        self.agent
            .as_deref()
            .ok_or_else(|| format!("workflow_agent_required: {}", self.id))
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

    const VALID: &str = r#"
id: example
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
    fn rejects_ambiguous_handlers_unbound_conditions_and_forward_dependencies() {
        assert!(Workflow::parse_for(VALID, &[], &["has_evidence"]).is_err());
        assert!(Workflow::parse_for(VALID, &["local_search"], &[]).is_err());
        for invalid in [
            VALID.replace("depends_on: [plan]", "depends_on: [finalize]"),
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
