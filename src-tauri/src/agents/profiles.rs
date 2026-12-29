//! Versioned profile routing. Settings select one profile; configuration may only
//! select user-facing features. Native helpers are implementation details.
use super::{
    agent_contract, contracts, workflow::Workflow, workflow_declaration, AgentKind, ResponseKind,
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const DEFAULT_CONFIG: &str = include_str!("../../../agents.conf");
const MAX_CONFIG_BYTES: u64 = 64 * 1024;
const MAX_PROFILES: usize = 64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    version: u32,
    profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    extends: Option<String>,
    #[serde(default)]
    agents: BTreeMap<String, String>,
    #[serde(default)]
    workflows: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AgentRoutes {
    // The public routing surface and resolved native implementation slots are
    // separate. The latter is not read directly from v3 settings.
    features: BTreeMap<String, String>,
    agents: BTreeMap<String, String>,
}

/// A feature name is stable independently of native adapter names. Existing
/// native domain runners own their request/result contracts and safety gates.
const FEATURES: &[(&str, &str)] = &[
    ("task_refinement_preview", "reference_aware_preview"),
    ("task_refinement_turn", "refinement_turn"),
    (
        "task_reference_investigation",
        "reference_aware_investigation",
    ),
    ("knowledge_draft", "knowledge_draft"),
    ("report_generation", "report_generation"),
    ("capture_intake", "capture_distillation"),
    ("notepad_organization", "notepad_organization"),
    ("task_conflict_review", "conflict_review"),
    ("image_summary", "image_summary"),
    ("task_history_distillation", "run_report_distillation"),
    ("knowledge_revision", "knowledge_revision_chat"),
    ("report_cleanup", "report_cleanup"),
    ("work_log_localization", "derived_translation"),
];

fn feature_contract(feature: &str) -> Option<&'static str> {
    FEATURES
        .iter()
        .find(|(name, _)| *name == feature)
        .map(|(_, contract)| *contract)
}

fn legacy_native_defaults() -> BTreeMap<String, String> {
    contracts::all()
        .iter()
        .map(|(id, contract)| {
            let implementation = match (id.as_str(), contract.output.format) {
                ("knowledge_draft_generation", _) => "knowledge_draft".to_owned(),
                (_, ResponseKind::NativeWorkflow) => format!("{id}_workflow"),
                _ => id.clone(),
            };
            (id.clone(), implementation)
        })
        .collect()
}

/// v1/v2 accepted only identity native bindings except the preview variants.
/// Remove those redundant identities in memory, preserving profile names,
/// inheritance and the supported experimental preview choice.
fn migrate_legacy_profile(
    agents: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let native = legacy_native_defaults();
    let mut features = BTreeMap::new();
    for (slot, id) in agents {
        let baseline = native
            .get(&slot)
            .ok_or_else(|| format!("unknown agent operation '{slot}'"))?;
        if !legacy_agent_compatible(&slot, baseline, &id)? {
            return Err(format!(
                "agent '{id}' is incompatible with operation '{slot}'"
            ));
        }
        if slot == "reference_aware_preview" {
            features.insert("task_refinement_preview".into(), id);
        }
    }
    Ok(features)
}

// Knowledge's standalone generation adapter is not the compound operation
// that prepares evidence, generates and transactionally saves the draft.
fn atomic_slot(id: &str) -> &str {
    if id == "knowledge_draft" {
        "knowledge_draft_generation"
    } else {
        id
    }
}

impl AgentRoutes {
    pub(crate) fn feature_agent(&self, feature: &str) -> Result<&str, String> {
        self.features.get(feature).map(String::as_str)
            .ok_or_else(|| format!("agents.conf: unknown feature '{feature}'"))
    }
    pub(crate) fn agent(&self, slot: &str) -> Result<&str, String> {
        self.agents
            .get(slot)
            .map(String::as_str)
            .ok_or_else(|| format!("agents.conf: unknown agent operation '{slot}'"))
    }

    pub(crate) fn atomic_agent(&self, id: &str) -> Result<&str, String> {
        let target = self.agent(atomic_slot(id))?;
        if agent_contract(target)?.2 != AgentKind::Atomic {
            return Err(format!("agents.conf: atomic adapter required for '{id}'"));
        }
        Ok(target)
    }

    /// The native domain selects an operation; its configured agent may be a
    /// workflow type. Actual step IDs come from the graph, not the profile.
    pub(crate) fn workflow(&self, slot: &str) -> Result<&str, String> {
        let target = self.agent(slot)?;
        if agent_contract(target)?.2 != AgentKind::Workflow {
            return Err(format!("agents.conf: workflow agent required for '{slot}'"));
        }
        Ok(target)
    }

    pub(crate) fn workflow_declaration(&self, slot: &str) -> Result<&'static str, String> {
        workflow_declaration(self.workflow(slot)?)
    }
    pub(crate) fn native_workflow(
        &self,
        slot: &str,
        native: &[&str],
        flags: &[&str],
    ) -> Result<Workflow, String> {
        Workflow::parse_for(self.workflow_declaration(slot)?, native, flags)
    }
    pub(crate) fn fast_preview_enabled(&self) -> Result<bool, String> {
        Ok(self.workflow("reference_aware_preview")? == "reference_aware_preview_fast_workflow")
    }
    pub(crate) fn preview_workflow(&self, fast: bool) -> Result<Workflow, String> {
        let declaration = if !fast && self.fast_preview_enabled()? {
            workflow_declaration("reference_aware_preview_workflow")?
        } else {
            self.workflow_declaration("reference_aware_preview")?
        };
        Workflow::parse_for(
            declaration,
            &["retrieve_exact_references"],
            &["requires_finalizer"],
        )
    }
}

fn profile_name_valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

fn parse(text: &str, location: &str) -> Result<Config, String> {
    let mut config: Config =
        serde_yaml::from_str(text).map_err(|e| format!("agents.conf ({location}): {e}"))?;
    if !matches!(config.version, 1 | 2 | 3) {
        return Err(format!(
            "agents.conf ({location}): unsupported version {}; expected 1, 2 or 3",
            config.version
        ));
    }
    if config.profiles.len() > MAX_PROFILES {
        return Err(format!(
            "agents.conf ({location}): at most {MAX_PROFILES} profiles are allowed"
        ));
    }
    for profile in config.profiles.values_mut() {
        if config.version == 1 {
            // v1 used separate maps; the only valid direct atomic mappings were
            // identities. Migrate them in memory, preserving local files.
            profile.agents = std::mem::take(&mut profile.agents)
                .into_iter()
                .map(|(key, agent)| (atomic_slot(&key).to_owned(), agent))
                .collect();
            for (slot, workflow) in profile.workflows.take().unwrap_or_default() {
                let id = format!("{workflow}_workflow");
                if profile.agents.insert(slot.clone(), id).is_some() {
                    return Err(format!(
                        "agents.conf ({location}): duplicate migrated operation '{slot}'"
                    ));
                }
            }
        } else if profile.workflows.is_some() {
            return Err(format!(
                "agents.conf ({location}): workflows is a version 1 field"
            ));
        }
        if config.version < 3 {
            profile.agents = migrate_legacy_profile(std::mem::take(&mut profile.agents))
                .map_err(|e| format!("agents.conf ({location}): {e}"))?;
        }
    }
    Ok(config)
}

pub(crate) fn config_path(settings_path: &Path) -> Result<PathBuf, String> {
    settings_path
        .parent()
        .map(|dir| dir.join("agents.conf"))
        .ok_or_else(|| "agents.conf: settings directory is unavailable".into())
}

fn read_override(settings_path: &Path) -> Result<Option<String>, String> {
    let path = config_path(settings_path)?;
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "agents.conf: could not read {}: {error}",
                path.display()
            ))
        }
    };
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("agents.conf: could not read {}: {e}", path.display()))?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!(
            "agents.conf: {} exceeds {MAX_CONFIG_BYTES} bytes",
            path.display()
        ));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| format!("agents.conf: {} must be UTF-8", path.display()))
}

fn extend_profiles(builtin: &mut Config, overlay: Config) -> Result<(), String> {
    for (name, incoming) in overlay.profiles {
        let profile = builtin.profiles.entry(name).or_default();
        if incoming.extends.is_some() {
            profile.extends = incoming.extends;
        }
        profile.agents.extend(incoming.agents);
    }
    if builtin.profiles.len() > MAX_PROFILES {
        return Err(format!(
            "agents.conf: at most {MAX_PROFILES} profiles are allowed after overrides"
        ));
    }
    Ok(())
}

/// Contract identity and version are checked independently of the concrete
/// agent. A matching schema/field list does not authorize a different native
/// execution graph: preserve the existing exact PromptId/provenance and domain
/// handler invariants until that operation supplies a general executor.
fn legacy_agent_compatible(slot: &str, baseline_id: &str, candidate: &str) -> Result<bool, String> {
    let baseline = agent_contract(baseline_id)?;
    let replacement = agent_contract(candidate)?;
    if baseline.0 != slot || baseline != replacement {
        return Ok(false);
    }
    Ok(match baseline.2 {
        AgentKind::Atomic => baseline_id == candidate,
        AgentKind::Workflow if slot == "reference_aware_preview" => matches!(
            candidate,
            "reference_aware_preview_workflow" | "reference_aware_preview_fast_workflow"
        ),
        AgentKind::Workflow => baseline_id == candidate,
    })
}

/// Resolve only the public feature bindings. For a single native model adapter
/// a workflow wrapper and its exact compatible atomic implementation are
/// interchangeable. Composite native handlers require a supported graph:
/// choosing an arbitrary graph would bypass persistence/provenance checks.
fn compile_routes(features: BTreeMap<String, String>) -> Result<AgentRoutes, String> {
    let mut agents = legacy_native_defaults();
    if features.len() != FEATURES.len() {
        return Err("agents.conf: all 13 feature routes must be configured".into());
    }
    for (feature, candidate) in &features {
        let contract_id = feature_contract(feature)
            .ok_or_else(|| format!("agents.conf: unknown feature '{feature}'"))?;
        let spec = contracts::all()
            .get(contract_id)
            .ok_or("missing feature contract")?;
        let (actual, version, kind) = agent_contract(candidate)?;
        if (actual, version) != (contract_id, spec.version) {
            return Err(format!(
                "agents.conf: agent '{candidate}' is incompatible with feature '{feature}'"
            ));
        }
        let baseline = agents
            .get(contract_id)
            .ok_or("missing native implementation")?
            .clone();
        if spec.output.format == ResponseKind::NativeWorkflow {
            let compatible = match contract_id {
                "reference_aware_preview" => matches!(
                    candidate.as_str(),
                    "reference_aware_preview_workflow" | "reference_aware_preview_fast_workflow"
                ),
                "refinement_turn" => matches!(
                    candidate.as_str(),
                    "refinement_turn_workflow" | "refinement_turn_fused_workflow"
                ),
                "report_generation" => matches!(
                    candidate.as_str(),
                    "report_generation_workflow" | "report_generation_lean_workflow" | "report_generation_grounded_workflow" | "report_generation_batch_grounded_workflow" | "report_generation_compact_workflow"
                ),
                "knowledge_draft" => matches!(candidate.as_str(), "knowledge_draft_workflow" | "knowledge_draft_compact_workflow" | "knowledge_draft_blocks_workflow"),

                "reference_aware_investigation" => matches!(
                    candidate.as_str(),
                    "reference_aware_investigation_workflow"
                        | "reference_aware_investigation_alias_workflow"
                ),
                _ => *candidate == baseline,
            };
            if kind != AgentKind::Workflow || !compatible {
                return Err(format!(
                    "agents.conf: incompatible native workflow for feature '{feature}'"
                ));
            }
            let graph = Workflow::manifest(workflow_declaration(candidate)?)?;
            if contract_id == "report_generation" {
                let nested = graph
                    .subworkflows
                    .get("report_task")
                    .ok_or("report generation requires a report task workflow")?;
                let compact = candidate == "report_generation_compact_workflow";
                let expected_subworkflows = if compact { 2 } else { 1 };
                if graph.subworkflows.len() != expected_subworkflows
                    || !matches!(nested.as_str(),
                        "report_task_workflow" | "report_task_lean_workflow" | "report_task_grounded_workflow" | "report_task_batch_grounded_workflow" | "report_task_compact_workflow")
                    || agent_contract(nested)? != ("report_task", 1, AgentKind::Workflow)
                {
                    return Err("invalid report task subworkflow".into());
                }
                if compact {
                    let fallback = graph.subworkflows.get("report_task_fallback").ok_or("compact report fallback missing")?;
                    if nested != "report_task_compact_workflow" || fallback != "report_task_batch_grounded_workflow"
                        || agent_contract(fallback)? != ("report_task", 1, AgentKind::Workflow) {
                        return Err("invalid compact report subworkflow binding".into());
                    }
                    let primary_graph = Workflow::manifest(workflow_declaration(nested)?)?;
                    let fallback_graph = Workflow::manifest(workflow_declaration(fallback)?)?;
                    for (flow, step_id, operation, expected) in [
                        (&primary_graph, "draft", "report_writer_compact", "report_writer_compact"),
                        (&fallback_graph, "draft", "report_writer", "report_writer_batch_grounded"),
                        (&graph, "extras", "report_extra_selector", "report_extra_selector_grounded"),
                    ] {
                        let step=flow.steps().iter().find(|s|s.id==step_id).ok_or("missing compact report agent step")?;
                        let selected=step.agent_id()?;
                        if selected!=expected || agent_contract(selected)?!=(operation,1,AgentKind::Atomic) {
                            return Err("invalid compact report agent binding".into());
                        }
                        agents.insert(operation.into(),selected.into());
                    }
                    agents.insert("report_task_fallback".into(),fallback.clone());
                } else if nested == "report_task_compact_workflow" {
                    return Err("compact report requires declared fallback".into());
                } else if matches!(nested.as_str(), "report_task_grounded_workflow" | "report_task_batch_grounded_workflow") {
                    let (expected_workflow, expected_writer) = if nested == "report_task_batch_grounded_workflow" {
                        ("report_generation_batch_grounded_workflow", "report_writer_batch_grounded")
                    } else {
                        ("report_generation_grounded_workflow", "report_writer_grounded")
                    };
                    if candidate != expected_workflow {
                        return Err("invalid grounded report workflow binding".into());
                    }
                    let nested_graph = Workflow::manifest(workflow_declaration(nested)?)?;
                    for (flow, step_id, operation, expected) in [
                        (&nested_graph, "draft", "report_writer", expected_writer),
                        (&graph, "extras", "report_extra_selector", "report_extra_selector_grounded"),
                    ] {
                        let step = flow.steps().iter().find(|step| step.id == step_id)
                            .ok_or("missing report agent step")?;
                        let selected = step.agent_id()?;
                        if selected != expected || agent_contract(selected)? != (operation, 1, AgentKind::Atomic) {
                            return Err("invalid grounded report agent binding".into());
                        }
                        agents.insert(operation.into(), selected.into());
                    }
                }
                agents.insert("report_task".into(), nested.clone());
            } else if !graph.subworkflows.is_empty() {
                return Err(format!("unsupported subworkflow for feature '{feature}'"));
            }
            agents.insert(contract_id.into(), candidate.clone());
            continue;
        }
        if kind == AgentKind::Atomic {
            // Typed legacy calls must preserve PromptId. The history feature
            // is compound, so it cannot omit its native increment/refresh.
            if feature == "task_history_distillation" || *candidate != baseline {
                return Err(format!(
                    "agents.conf: incompatible atomic implementation for feature '{feature}'"
                ));
            }
            agents.insert(contract_id.into(), candidate.clone());
            continue;
        }
        let graph = Workflow::manifest(workflow_declaration(candidate)?)?;
        if graph.feature.as_deref() != Some(feature) || !graph.subworkflows.is_empty() {
            return Err(format!(
                "agents.conf: incompatible workflow wrapper for feature '{feature}'"
            ));
        }
        let steps = graph.steps();
        if feature == "task_history_distillation" {
            // These are durable native paths, not arbitrary model calls.
            if steps.len() != 3
                || steps[0].id != "generate"
                || steps[0].agent_id()? != baseline
                || steps[1].id != "increment"
                || steps[1].native_id()? != "apply_task_journey_increment"
                || steps[1].depends_on != ["generate"]
                || steps[2].id != "refresh_lineage"
                || steps[2].agent_id()? != "task_journey"
                || steps[2].when.as_deref() != Some("lineage_refresh")
            {
                return Err("invalid task history workflow declaration".into());
            }
            agents.insert("task_journey".into(), steps[2].agent_id()?.into());
        } else if feature == "knowledge_revision" && matches!(candidate.as_str(),"knowledge_revision_patch_workflow" | "knowledge_revision_patch_compact_workflow") {
            // The patch is a separate intermediate contract. The public
            // feature still returns and validates the canonical full candidate.
            let patch_agent=if candidate=="knowledge_revision_patch_compact_workflow" {"knowledge_revision_patch_compact"} else {"knowledge_revision_patch"};
            if steps.len() != 3
                || steps[0].agent_id()? != patch_agent
                || steps[0].when.as_deref() != Some("patch_eligible")
                || !steps[0].depends_on.is_empty()
                || steps[1].native_id()? != "reconstruct_review_candidate"
                || steps[1].depends_on != [steps[0].id.as_str()]
                || steps[1].when.as_deref() != Some("patch_candidate")
                || steps[2].agent_id()? != baseline
                || steps[2].depends_on != [steps[1].id.as_str()]
                || steps[2].when.as_deref() != Some("fallback_required")
            {
                return Err("invalid Knowledge revision patch workflow".into());
            }
            agents.insert(contract_id.into(), baseline.clone());
            continue;
        } else if steps.len() != 1
            || steps[0].agent_id()? != baseline
            || steps[0].when.is_some()
            || !steps[0].depends_on.is_empty()
        {
            return Err(format!(
                "agents.conf: incompatible one-step workflow for feature '{feature}'"
            ));
        }
        agents.insert(contract_id.into(), steps[0].agent_id()?.into());
    }
    Ok(AgentRoutes { features, agents })
}

fn inherited_routes(
    profiles: &BTreeMap<String, Profile>,
    defaults: &BTreeMap<String, String>,
    name: &str,
    stack: &mut Vec<String>,
    resolved: &mut BTreeMap<String, AgentRoutes>,
) -> Result<AgentRoutes, String> {
    if let Some(routes) = resolved.get(name) {
        return Ok(routes.clone());
    }
    if stack.iter().any(|previous| previous == name) {
        stack.push(name.into());
        return Err(format!(
            "agents.conf: profile inheritance cycle ({})",
            stack.join(" -> ")
        ));
    }
    let profile = profiles
        .get(name)
        .ok_or_else(|| format!("agents.conf: unknown inherited profile '{name}'"))?;
    stack.push(name.into());
    let mut features = if let Some(parent) = profile.extends.as_deref() {
        inherited_routes(profiles, defaults, parent, stack, resolved)?.features
    } else if name != "default" {
        inherited_routes(profiles, defaults, "default", stack, resolved)?.features
    } else {
        defaults.clone()
    };
    for (feature, candidate) in &profile.agents {
        if feature_contract(feature).is_none() {
            return Err(format!(
                "agents.conf: profile '{name}' has unknown feature '{feature}'"
            ));
        }
        features.insert(feature.clone(), candidate.clone());
    }
    let routes = compile_routes(features)?;
    stack.pop();
    resolved.insert(name.into(), routes.clone());
    Ok(routes)
}

fn load_profiles(config_override: Option<&str>) -> Result<BTreeMap<String, AgentRoutes>, String> {
    let mut config = parse(DEFAULT_CONFIG, "built-in")?;
    let defaults = config
        .profiles
        .get("default")
        .ok_or_else(|| "agents.conf: built-in default profile missing".to_string())?
        .agents
        .clone();
    if let Some(text) = config_override {
        extend_profiles(&mut config, parse(text, "local override")?)?;
    }
    let mut resolved = BTreeMap::new();
    for name in config.profiles.keys() {
        if !profile_name_valid(name) {
            return Err(format!("agents.conf: invalid profile name '{name}'"));
        }
        inherited_routes(
            &config.profiles,
            &defaults,
            name,
            &mut Vec::new(),
            &mut resolved,
        )?;
    }
    Ok(resolved)
}

pub(crate) fn available_profiles(settings_path: &Path) -> Result<Vec<String>, String> {
    let overlay = read_override(settings_path)?;
    Ok(load_profiles(overlay.as_deref())?.into_keys().collect())
}

pub(crate) fn load_resolved(settings_path: &Path, profile: &str) -> Result<AgentRoutes, String> {
    let overlay = read_override(settings_path)?;
    load_profiles(overlay.as_deref())?
        .remove(profile)
        .ok_or_else(|| format!("agents.conf: unknown selected profile '{profile}'"))
}

pub(crate) fn resolve(settings_path: &Path) -> Result<AgentRoutes, String> {
    let profile = crate::native::settings::agent_profile(settings_path)?;
    load_resolved(settings_path, &profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_routes_select_atomic_or_workflow_agents_and_fast_changes_only_preview() {
        let profiles = load_profiles(None).unwrap();
        let default = &profiles["default"];
        let fast = &profiles["fast"];
        assert_eq!(default.features.len(), 13);
        for selected in default.features.values() {
            assert_eq!(agent_contract(selected).unwrap().2, AgentKind::Workflow);
        }
        assert_eq!(default.agents.len(), contracts::all().len());
        for &(id, _, prompt) in super::super::BUILTIN_AGENTS {
            if prompt.is_some() && !id.ends_with("_grounded") {
                assert_eq!(default.atomic_agent(id).unwrap(), id);
            }
        }
        assert_eq!(
            default.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview_workflow"
        );
        assert_eq!(
            fast.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview_fast_workflow"
        );
        let mut other = fast.agents.clone();
        other.insert(
            "reference_aware_preview".into(),
            "reference_aware_preview_workflow".into(),
        );
        assert_eq!(default.agents, other);
        assert!(default
            .workflow_declaration("reference_aware_preview")
            .unwrap()
            .contains("type: workflow"));
        assert!(fast
            .workflow_declaration("reference_aware_preview")
            .unwrap()
            .contains("id: reference_aware_preview_fast_workflow"));
        assert!(default.workflow("report_writer").is_err());
    }

    #[test]
    fn local_v1_override_migrates_in_memory_and_v2_uses_one_agent_map() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        assert_eq!(
            available_profiles(&settings).unwrap(),
            ["default", "fast", "fused_turn", "latency", "latency_batch", "latency_blocks", "latency_compact_report", "lean_report", "optimized", "reference_alias", "revision_patch", "revision_patch_compact"]
        );
        let legacy = r#"
version: 1
profiles:
  mid:
    extends: fast
    workflows:
      reference_aware_preview: reference_aware_preview
  office:
    extends: mid
  simple:
    agents:
      report_writer: report_writer
      knowledge_draft: knowledge_draft
"#;
        let path = temp.path().join("agents.conf");
        std::fs::write(&path, legacy).unwrap();
        assert_eq!(
            available_profiles(&settings).unwrap(),
            ["default", "fast", "fused_turn", "latency", "latency_batch", "latency_blocks", "latency_compact_report", "lean_report", "mid", "office", "optimized", "reference_alias", "revision_patch", "revision_patch_compact", "simple"]
        );
        let office = load_resolved(&settings, "office").unwrap();
        assert_eq!(
            office.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview_workflow"
        );
        assert_eq!(
            office.atomic_agent("knowledge_draft").unwrap(),
            "knowledge_draft"
        );
        assert_eq!(
            office.workflow("knowledge_draft").unwrap(),
            "knowledge_draft_workflow"
        );
        assert_eq!(
            load_resolved(&settings, "simple").unwrap().agents,
            load_resolved(&settings, "default").unwrap().agents
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), legacy);
        std::fs::write(&path, "version: 2\nprofiles:\n  custom:\n    extends: default\n    agents: {reference_aware_preview: reference_aware_preview_fast_workflow}").unwrap();
        assert_eq!(
            load_resolved(&settings, "custom")
                .unwrap()
                .workflow("reference_aware_preview")
                .unwrap(),
            "reference_aware_preview_fast_workflow"
        );
        assert!(load_resolved(&settings, "unknown")
            .unwrap_err()
            .contains("unknown selected profile"));
    }

    #[test]
    fn v3_profiles_choose_features_not_internal_slots() {
        let profiles = load_profiles(Some(
            r#"
version: 3
profiles:
  atomic_capture:
    agents:
      capture_intake: capture_distillation
"#,
        ))
        .unwrap();
        let default = &profiles["default"];
        let atomic = &profiles["atomic_capture"];
        assert_eq!(atomic.features["capture_intake"], "capture_distillation");
        assert_eq!(default.agents, atomic.agents);
        let latency = &profiles["latency"];
        assert_eq!(latency.atomic_agent("report_writer").unwrap(), "report_writer_grounded");
        assert_eq!(latency.atomic_agent("report_extra_selector").unwrap(), "report_extra_selector_grounded");
        assert_eq!(latency.workflow("report_task").unwrap(), "report_task_grounded_workflow");
        assert_eq!(latency.workflow("knowledge_draft").unwrap(), "knowledge_draft_compact_workflow");
        let batch = &profiles["latency_batch"];
        assert_eq!(batch.atomic_agent("report_writer").unwrap(), "report_writer_batch_grounded");
        assert_eq!(batch.workflow("report_task").unwrap(), "report_task_batch_grounded_workflow");
        assert_eq!(batch.workflow("knowledge_draft").unwrap(), "knowledge_draft_compact_workflow");
        let compact = &profiles["latency_compact_report"];
        assert_eq!(compact.workflow("report_task").unwrap(), "report_task_compact_workflow");
        assert_eq!(compact.workflow("report_task_fallback").unwrap(), "report_task_batch_grounded_workflow");
        assert_eq!(compact.atomic_agent("report_writer_compact").unwrap(), "report_writer_compact");
        assert_eq!(compact.atomic_agent("report_writer").unwrap(), "report_writer_batch_grounded");
        let optimized = &profiles["optimized"];
        // The public profile changes exactly six compatible feature routes.
        // All thirteen are declared explicitly; no internal agent keys leak.
        let mut optimized_expected = default.features.clone();
        for feature in ["task_refinement_preview", "task_refinement_turn", "task_reference_investigation", "knowledge_draft", "report_generation", "knowledge_revision"] {
            let source = match feature {
                "task_refinement_preview" | "task_refinement_turn" => &profiles["fused_turn"],
                "task_reference_investigation" => &profiles["reference_alias"],
                "knowledge_draft" => &profiles["latency"],
                "report_generation" => &profiles["latency_compact_report"],
                "knowledge_revision" => &profiles["revision_patch_compact"],
                _ => unreachable!(),
            };
            optimized_expected.insert(feature.into(), source.features[feature].clone());
        }
        assert_eq!(optimized.features.len(), 13);
        assert_eq!(optimized.features, optimized_expected);
        assert_eq!(optimized.atomic_agent("report_writer_compact").unwrap(), "report_writer_compact");
        assert_eq!(optimized.workflow("report_task_fallback").unwrap(), "report_task_batch_grounded_workflow");
        assert_eq!(optimized.workflow("reference_aware_preview").unwrap(), "reference_aware_preview_fast_workflow");
        assert!(optimized.fast_preview_enabled().unwrap());
        let blocks = &profiles["latency_blocks"];
        assert_eq!(blocks.workflow("knowledge_draft").unwrap(), "knowledge_draft_blocks_workflow");
        assert_eq!(blocks.workflow("report_generation").unwrap(), latency.workflow("report_generation").unwrap());
        let lean = &profiles["lean_report"];
        assert_eq!(
            lean.workflow("report_generation").unwrap(),
            "report_generation_lean_workflow"
        );
        assert_eq!(
            lean.workflow("report_task").unwrap(),
            "report_task_lean_workflow"
        );
        assert_eq!(
            default.workflow("report_task").unwrap(),
            "report_task_workflow"
        );
        for invalid in [
            "version: 3\nprofiles:\n  broken:\n    agents: {report_verifier: report_verifier}",
            "version: 3\nprofiles:\n  broken:\n    agents: {capture_intake: report_cleanup}",
            "version: 3\nprofiles:\n  broken:\n    agents: {report_generation: report_task_workflow}",
        ] {
            assert!(load_profiles(Some(invalid)).is_err(), "{invalid}");
        }
    }

    #[test]
    fn rejects_malformed_unknown_and_incompatible_routes_and_inheritance() {
        for (yaml, expected) in [
            ("version: 99\nprofiles: {}", "unsupported version"),
            ("version: 2\nprofiles: []", "invalid type"),
            ("version: 2\nunknown: true\nprofiles: {}", "unknown field"),
            ("version: 2\nprofiles:\n  broken:\n    extends: missing", "unknown inherited profile"),
            ("version: 2\nprofiles:\n  a:\n    extends: b\n  b:\n    extends: a", "inheritance cycle"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {missing: report_writer}", "unknown agent operation"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {report_writer: missing}", "unknown agent"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {report_writer: work_preview_finalizer}", "incompatible"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {report_writer: report_cleanup}", "incompatible"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {capture_assistance: completed_solution_chat}", "incompatible"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {report_generation: reference_aware_preview_fast_workflow}", "incompatible"),
            ("version: 2\nprofiles:\n  broken:\n    agents: {reference_aware_preview: work_preview_fast}", "incompatible"),
            ("version: 2\nprofiles:\n  broken:\n    workflows: {reference_aware_preview: reference_aware_preview_fast}", "version 1 field"),
            ("version: 1\nprofiles:\n  broken:\n    workflows: {reference_aware_preview: ../../script}", "unknown agent"),
        ] {
            let error = load_profiles(Some(yaml)).unwrap_err();
            assert!(error.contains(expected), "{error}; expected {expected}");
        }
    }
}
