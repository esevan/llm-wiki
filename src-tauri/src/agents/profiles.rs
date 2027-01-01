//! Versioned profile routing. Settings select one profile; configuration may only
//! select user-facing features. Native helpers are implementation details.
use super::{
    agent_contract, contracts, workflow::{TransportOptions, Workflow}, workflow_declaration, AgentKind, ResponseKind,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const DEFAULT_CONFIG: &str = include_str!("../../../agents.conf");
include!(concat!(env!("OUT_DIR"), "/profile_assets.rs"));
const MAX_CONFIG_BYTES: u64 = 64 * 1024;
const MAX_PROFILES: usize = 64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    version: u32,
    profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ImportManifest {
    version: u32,
    profiles: BTreeMap<String, ProfileImport>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProfileImport {
    import: String,
}

/// An imported file is a leaf profile, never another registry. It shares the
/// public feature map and inheritance semantics of inline v3 profiles.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportedProfile {
    extends: Option<String>,
    #[serde(default)]
    agents: BTreeMap<String, String>,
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
    transport: BTreeMap<String, TransportOptions>,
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
    ("wiki_chat", "wiki_chat"),
    ("input_screening", "input_screening"),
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
    pub(crate) fn transport(&self, slot: &str) -> TransportOptions {
        self.transport.get(slot).copied().unwrap_or_default()
    }

    pub(crate) fn feature_agent(&self, feature: &str) -> Result<&str, String> {
        self.features
            .get(feature)
            .map(String::as_str)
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
        Ok(matches!(self.workflow("reference_aware_preview")?, "reference_aware_preview_fast_workflow" | "reference_aware_preview_prefetch_workflow" | "reference_aware_preview_compact_workflow" | "reference_aware_preview_compact_facts_workflow"))
    }
    pub(crate) fn prefetch_preview_enabled(&self) -> Result<bool, String> {
        Ok(matches!(self.workflow("reference_aware_preview")?, "reference_aware_preview_prefetch_workflow" | "reference_aware_preview_compact_workflow" | "reference_aware_preview_compact_facts_workflow"))
    }
    pub(crate) fn compact_preview_wire_enabled(&self) -> Result<bool, String> {
        Ok(matches!(self.workflow("reference_aware_preview")?, "reference_aware_preview_compact_workflow" | "reference_aware_preview_compact_facts_workflow"))
    }
    pub(crate) fn compact_preview_facts_enabled(&self) -> Result<bool, String> {
        Ok(self.workflow("reference_aware_preview")? == "reference_aware_preview_compact_facts_workflow")
    }
    pub(crate) fn preview_workflow(&self, fast: bool) -> Result<Workflow, String> {
        let declaration = if !fast && self.fast_preview_enabled()? {
            workflow_declaration("reference_aware_preview_workflow")?
        } else if self.prefetch_preview_enabled()? {
            workflow_declaration("reference_aware_preview_fast_workflow")?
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

fn yaml_value(text: &str, location: &str) -> Result<serde_yaml::Value, String> {
    // The YAML value mapping visitor rejects duplicate keys before typed maps
    // (which would otherwise overwrite a repeated name) are deserialized.
    serde_yaml::from_str(text).map_err(|e| format!("agents.conf ({location}): {e}"))
}

fn typed_yaml<T: DeserializeOwned>(value: serde_yaml::Value, location: &str) -> Result<T, String> {
    serde_yaml::from_value(value).map_err(|e| format!("agents.conf ({location}): {e}"))
}

enum ImportSource<'a> {
    Bundled,
    Local(&'a Path),
    #[cfg(test)]
    InlineOnly,
}

fn parse(text: &str, location: &str, source: ImportSource<'_>) -> Result<Config, String> {
    let value = yaml_value(text, location)?;
    if value.get("version").and_then(serde_yaml::Value::as_u64) == Some(4) {
        return parse_import_manifest(typed_yaml(value, location)?, location, source);
    }
    let mut config: Config = typed_yaml(value, location)?;
    if !matches!(config.version, 1 | 2 | 3) {
        return Err(format!(
            "agents.conf ({location}): unsupported version {}; expected 1, 2, 3 or 4",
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

/// Use portable, normalized relative paths. Reject Windows prefixes and
/// separators on all hosts, dot components, root paths and parent traversal.
fn valid_import_path(path: &str) -> bool {
    !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
        && Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        && Path::new(path).extension().is_some_and(|ext| ext == "conf")
}

fn parse_import_manifest(
    manifest: ImportManifest,
    location: &str,
    source: ImportSource<'_>,
) -> Result<Config, String> {
    if manifest.version != 4 || manifest.profiles.len() > MAX_PROFILES {
        return Err(format!(
            "agents.conf ({location}): at most {MAX_PROFILES} imported profiles are allowed"
        ));
    }
    let mut profiles = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (name, entry) in manifest.profiles {
        if !profile_name_valid(&name) {
            return Err(format!(
                "agents.conf ({location}): invalid profile name '{name}'"
            ));
        }
        if !valid_import_path(&entry.import) {
            return Err(format!(
                "agents.conf ({location}): invalid relative profile import '{}'",
                entry.import
            ));
        }
        let (identity, text) = match &source {
            ImportSource::Bundled => {
                let text = BUILTIN_PROFILES
                    .iter()
                    .find(|(path, _)| *path == entry.import)
                    .map(|(_, text)| *text)
                    .ok_or_else(|| {
                        format!(
                            "agents.conf ({location}): missing bundled profile import '{}'",
                            entry.import
                        )
                    })?;
                if text.len() as u64 > MAX_CONFIG_BYTES {
                    return Err(format!("agents.conf ({location}): profile import '{}' exceeds {MAX_CONFIG_BYTES} bytes", entry.import));
                }
                (PathBuf::from(&entry.import), text.to_owned())
            }
            ImportSource::Local(directory) => {
                let root = fs::canonicalize(directory).map_err(|e| {
                    format!("agents.conf ({location}): could not resolve profile directory: {e}")
                })?;
                let path = fs::canonicalize(root.join(&entry.import)).map_err(|e| {
                    format!(
                        "agents.conf ({location}): could not resolve profile import '{}': {e}",
                        entry.import
                    )
                })?;
                if !path.starts_with(&root) || path == root {
                    return Err(format!(
                        "agents.conf ({location}): profile import '{}' escapes config directory",
                        entry.import
                    ));
                }
                let metadata = fs::metadata(&path).map_err(|e| {
                    format!(
                        "agents.conf ({location}): could not read profile import '{}': {e}",
                        entry.import
                    )
                })?;
                if !metadata.is_file() {
                    return Err(format!(
                        "agents.conf ({location}): profile import '{}' is not a regular file",
                        entry.import
                    ));
                }
                let file = File::open(&path).map_err(|e| {
                    format!(
                        "agents.conf ({location}): could not read profile import '{}': {e}",
                        entry.import
                    )
                })?;
                let text = read_config_file(file, &path)?;
                (path, text)
            }
            #[cfg(test)]
            ImportSource::InlineOnly => {
                return Err(format!(
                    "agents.conf ({location}): imports require a config directory"
                ))
            }
        };
        if !seen.insert(identity) {
            return Err(format!(
                "agents.conf ({location}): duplicate profile import '{}'",
                entry.import
            ));
        }
        let import_location = format!("{location}: {}", entry.import);
        let profile: ImportedProfile =
            typed_yaml(yaml_value(&text, &import_location)?, &import_location)?;
        profiles.insert(
            name,
            Profile {
                extends: profile.extends,
                agents: profile.agents,
                workflows: None,
            },
        );
    }
    Ok(Config {
        version: 4,
        profiles,
    })
}

pub(crate) fn config_path(settings_path: &Path) -> Result<PathBuf, String> {
    settings_path
        .parent()
        .map(|dir| dir.join("agents.conf"))
        .ok_or_else(|| "agents.conf: settings directory is unavailable".into())
}

fn read_override(settings_path: &Path) -> Result<Option<String>, String> {
    read_optional_config(&config_path(settings_path)?)
}

fn read_optional_config(path: &Path) -> Result<Option<String>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "agents.conf: could not read {}: {error}",
                path.display()
            ))
        }
    };
    Ok(Some(read_config_file(file, path)?))
}

fn read_config_file(file: File, path: &Path) -> Result<String, String> {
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
    String::from_utf8(bytes).map_err(|_| format!("agents.conf: {} must be UTF-8", path.display()))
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
    let mut transport = BTreeMap::new();
    if features.len() != FEATURES.len() {
        return Err(format!("agents.conf: all {} feature routes must be configured", FEATURES.len()));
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
                    "reference_aware_preview_workflow" | "reference_aware_preview_fast_workflow" | "reference_aware_preview_prefetch_workflow" | "reference_aware_preview_compact_workflow" | "reference_aware_preview_compact_facts_workflow"
                ),
                "refinement_turn" => matches!(
                    candidate.as_str(),
                    "refinement_turn_workflow" | "refinement_turn_fused_workflow" | "refinement_turn_compact_workflow"
                ),
                "report_generation" => matches!(
                    candidate.as_str(),
                    "report_generation_workflow"
                        | "report_generation_lean_workflow"
                        | "report_generation_compact_workflow"
                ),
                "knowledge_draft" => matches!(
                    candidate.as_str(),
                    "knowledge_draft_workflow" | "knowledge_draft_compact_workflow" | "knowledge_draft_text_catalog_workflow" | "knowledge_draft_claim_compact_workflow"
                ),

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
                    || !matches!(
                        nested.as_str(),
                        "report_task_workflow"
                            | "report_task_lean_workflow"
                            | "report_task_compact_workflow"
                    )
                    || agent_contract(nested)? != ("report_task", 1, AgentKind::Workflow)
                {
                    return Err("invalid report task subworkflow".into());
                }
                if compact {
                    let fallback = graph
                        .subworkflows
                        .get("report_task_fallback")
                        .ok_or("compact report fallback missing")?;
                    if nested != "report_task_compact_workflow"
                        || fallback != "report_task_batch_grounded_workflow"
                        || agent_contract(fallback)? != ("report_task", 1, AgentKind::Workflow)
                    {
                        return Err("invalid compact report subworkflow binding".into());
                    }
                    let primary_graph = Workflow::manifest(workflow_declaration(nested)?)?;
                    let fallback_graph = Workflow::manifest(workflow_declaration(fallback)?)?;
                    for (flow, step_id, operation, expected) in [
                        (
                            &primary_graph,
                            "draft",
                            "report_writer_compact",
                            "report_writer_compact",
                        ),
                        (
                            &fallback_graph,
                            "draft",
                            "report_writer",
                            "report_writer_batch_grounded",
                        ),
                        (
                            &graph,
                            "extras",
                            "report_extra_selector",
                            "report_extra_selector_grounded",
                        ),
                    ] {
                        let step = flow
                            .steps()
                            .iter()
                            .find(|s| s.id == step_id)
                            .ok_or("missing compact report agent step")?;
                        let selected = step.agent_id()?;
                        if selected != expected
                            || agent_contract(selected)? != (operation, 1, AgentKind::Atomic)
                        {
                            return Err("invalid compact report agent binding".into());
                        }
                        agents.insert(operation.into(), selected.into());
                    }
                    agents.insert("report_task_fallback".into(), fallback.clone());
                } else if nested == "report_task_compact_workflow" {
                    return Err("compact report requires declared fallback".into());
                }
                agents.insert("report_task".into(), nested.clone());
            } else if !graph.subworkflows.is_empty() {
                return Err(format!("unsupported subworkflow for feature '{feature}'"));
            }
            agents.insert(contract_id.into(), candidate.clone());
            continue;
        }
        if kind == AgentKind::Atomic {
            if !super::definition(candidate)?.tools.is_empty() { return Err("tool agent requires a workflow with a declared loop".into()); }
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
        if let Some(policy) = graph.tool_loop {
            let selected = steps[0].agent_id()?;
            if policy.until != super::workflow::LoopEnd::FinalAnswer
                || super::agent_contract(selected)? != (contract_id, spec.version, AgentKind::Atomic)
                || super::definition(selected)?.tools.is_empty()
            { return Err("incompatible declared tool loop".into()); }
            if graph.transport.reasoning_effort.is_some() { transport.insert(contract_id.into(), graph.transport); }
            agents.insert(contract_id.into(), selected.into());
            continue;
        }
        if !super::definition(&baseline).map(|d| d.tools.is_empty()).unwrap_or(true) {
            return Err("tool agent requires a declared loop".into());
        }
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
        } else if feature == "knowledge_revision"
            && candidate == "knowledge_revision_patch_compact_workflow"
        {
            // The patch is a separate intermediate contract. The public
            // feature still returns and validates the canonical full candidate.
            let patch_agent = "knowledge_revision_patch_compact";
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
        if graph.transport.reasoning_effort.is_some() { transport.insert(contract_id.into(), graph.transport); }
        agents.insert(contract_id.into(), steps[0].agent_id()?.into());
    }
    Ok(AgentRoutes { features, agents, transport })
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

fn base_config(
    config_override: Option<(&str, ImportSource<'_>)>,
) -> Result<(Config, BTreeMap<String, String>), String> {
    let mut config = parse(DEFAULT_CONFIG, "built-in", ImportSource::Bundled)?;
    let defaults = config
        .profiles
        .get("default")
        .ok_or("agents.conf: built-in default profile missing")?
        .agents
        .clone();
    if let Some((text, source)) = config_override {
        extend_profiles(&mut config, parse(text, "local override", source)?)?;
    }
    Ok((config, defaults))
}

fn resolve_all(
    config: &Config,
    defaults: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, AgentRoutes>, String> {
    let mut resolved = BTreeMap::new();
    for name in config.profiles.keys() {
        if !profile_name_valid(name) {
            return Err(format!("agents.conf: invalid profile name '{name}'"));
        }
        inherited_routes(
            &config.profiles,
            defaults,
            name,
            &mut Vec::new(),
            &mut resolved,
        )?;
    }
    Ok(resolved)
}

#[cfg(test)]
fn load_profiles(config_override: Option<&str>) -> Result<BTreeMap<String, AgentRoutes>, String> {
    let (config, defaults) =
        base_config(config_override.map(|text| (text, ImportSource::InlineOnly)))?;
    resolve_all(&config, &defaults)
}

const MANAGED_REGISTRY: &str = "imported-profiles.conf";
const MANAGED_DIRECTORY: &str = "imported-profiles";
static IMPORT_LOCK: Mutex<()> = Mutex::new(());

fn managed_manifest(directory: &Path) -> Result<ImportManifest, String> {
    let path = directory.join(MANAGED_REGISTRY);
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file() || m.file_type().is_symlink()) {
        return Err("Imported profile registry must be a regular file".into());
    }
    let manifest = match read_optional_config(&path)? {
        Some(text) => {
            typed_yaml::<ImportManifest>(yaml_value(&text, MANAGED_REGISTRY)?, MANAGED_REGISTRY)?
        }
        None => ImportManifest {
            version: 4,
            profiles: BTreeMap::new(),
        },
    };
    if manifest.version != 4
        || manifest.profiles.iter().any(|(name, entry)| {
            !profile_name_valid(name) || entry.import != format!("{MANAGED_DIRECTORY}/{name}.conf")
        })
    {
        return Err("Invalid managed imported profile registry".into());
    }
    Ok(manifest)
}

fn insert_managed(config: &mut Config, incoming: Config) -> Result<(), String> {
    for (name, profile) in incoming.profiles {
        if config.profiles.contains_key(&name) {
            return Err(format!("Profile '{name}' already exists"));
        }
        config.profiles.insert(name, profile);
    }
    if config.profiles.len() > MAX_PROFILES {
        return Err(format!("At most {MAX_PROFILES} profiles are allowed"));
    }
    Ok(())
}

fn settings_config(
    settings_path: &Path,
) -> Result<(Config, BTreeMap<String, String>, ImportManifest), String> {
    let overlay = read_override(settings_path)?;
    let directory = settings_path
        .parent()
        .ok_or("agents.conf: settings directory is unavailable")?;
    let (mut config, defaults) = base_config(
        overlay
            .as_deref()
            .map(|text| (text, ImportSource::Local(directory))),
    )?;
    let manifest = managed_manifest(directory)?;
    let managed_yaml = serde_yaml::to_string(&manifest).map_err(|e| e.to_string())?;
    let imported = parse(
        &managed_yaml,
        MANAGED_REGISTRY,
        ImportSource::Local(directory),
    )?;
    insert_managed(&mut config, imported)?;
    Ok((config, defaults, manifest))
}

fn load_settings_profiles(settings_path: &Path) -> Result<BTreeMap<String, AgentRoutes>, String> {
    let (config, defaults, _) = settings_config(settings_path)?;
    resolve_all(&config, &defaults)
}

fn create_profile_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|e| format!("Could not create profile file: {e}"))?;
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("Could not write profile file: {error}"));
    }
    Ok(())
}

/// Register a standalone validated profile without activating it. The managed
/// registry commits last using atomic replacement; manual agents.conf is never
/// rewritten. Readers see either the previous registry or the complete import.
pub(crate) fn import_profile(
    settings_path: &Path,
    filename: &str,
    bytes: &[u8],
) -> Result<(String, Vec<String>), String> {
    let name = filename.strip_suffix(".conf").filter(|name| profile_name_valid(name))
        .ok_or("Profile filename must use lowercase letters, digits, underscores or hyphens and end with .conf")?;
    // Windows device basenames are not safe filenames even with an extension.
    if matches!(name, "con" | "prn" | "aux" | "nul")
        || ((name.starts_with("com") || name.starts_with("lpt"))
            && name.len() == 4
            && name.as_bytes()[3].is_ascii_digit())
    {
        return Err("Reserved profile filename".into());
    }
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("Profile file exceeds 64 KiB".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Profile file must be UTF-8")?;
    let profile: ImportedProfile = typed_yaml(yaml_value(text, filename)?, filename)?;
    let _lock = IMPORT_LOCK
        .lock()
        .map_err(|_| "Profile import is unavailable")?;
    let (mut config, defaults, mut manifest) = settings_config(settings_path)?;
    if config.profiles.contains_key(name) {
        return Err(format!(
            "Profile '{name}' already exists; choose a different filename"
        ));
    }
    let incoming = Config {
        version: 4,
        profiles: BTreeMap::from([(
            name.to_owned(),
            Profile {
                extends: profile.extends,
                agents: profile.agents,
                workflows: None,
            },
        )]),
    };
    insert_managed(&mut config, incoming)?;
    let profiles = resolve_all(&config, &defaults)?.into_keys().collect();
    let directory = settings_path
        .parent()
        .ok_or("Settings directory is unavailable")?;
    // No filesystem changes until after complete registry and route validation.
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let profile_dir = directory.join(MANAGED_DIRECTORY);
    match fs::create_dir(&profile_dir) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.to_string()),
    }
    if !fs::symlink_metadata(&profile_dir)
        .map_err(|e| e.to_string())?
        .is_dir()
    {
        return Err("Imported profile directory must be a real directory".into());
    }
    let path = profile_dir.join(filename);
    manifest.profiles.insert(
        name.to_owned(),
        ProfileImport {
            import: format!("{MANAGED_DIRECTORY}/{filename}"),
        },
    );
    let manifest_bytes = serde_yaml::to_string(&manifest).map_err(|e| e.to_string())?;
    if manifest_bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("Imported profile registry exceeds 64 KiB".into());
    }
    let temporary = directory.join(format!(".imported-profiles.{}.tmp", uuid::Uuid::new_v4()));
    create_profile_file(&path, bytes)?;
    let committed = create_profile_file(&temporary, manifest_bytes.as_bytes()).and_then(|_| {
        crate::native::vault::replace_file(&temporary, &directory.join(MANAGED_REGISTRY))
            .map_err(|e| format!("Could not register imported profile: {e}"))
    });
    if let Err(error) = committed {
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok((name.to_owned(), profiles))
}

pub(crate) fn available_profiles(settings_path: &Path) -> Result<Vec<String>, String> {
    Ok(load_settings_profiles(settings_path)?.into_keys().collect())
}

pub(crate) fn load_resolved(settings_path: &Path, profile: &str) -> Result<AgentRoutes, String> {
    load_settings_profiles(settings_path)?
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
    fn bundled_routes_select_exact_six_measured_fast_features() {
        let profiles = load_profiles(None).unwrap();
        let default = &profiles["default"];
        let fast = &profiles["fast"];
        assert_eq!(default.features.len(), FEATURES.len());
        for (feature, selected) in &default.features {
            let kind = if feature == "input_screening" { AgentKind::Atomic } else { AgentKind::Workflow };
            assert_eq!(agent_contract(selected).unwrap().2, kind);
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
        let expected = [
            (
                "task_refinement_preview",
                "reference_aware_preview_fast_workflow",
            ),
            ("task_refinement_turn", "refinement_turn_fused_workflow"),
            (
                "task_reference_investigation",
                "reference_aware_investigation_alias_workflow",
            ),
            ("knowledge_draft", "knowledge_draft_compact_workflow"),
            ("report_generation", "report_generation_compact_workflow"),
            (
                "knowledge_revision",
                "knowledge_revision_patch_compact_workflow",
            ),
        ];
        let mut features = default.features.clone();
        for (feature, agent) in expected {
            assert_ne!(default.features[feature], agent);
            features.insert(feature.into(), agent.into());
        }
        assert_eq!(fast.features, features);
        assert_eq!(fast.features.len(), FEATURES.len());
        assert_eq!(
            fast.atomic_agent("report_writer_compact").unwrap(),
            "report_writer_compact"
        );
        assert_eq!(
            fast.workflow("report_task_fallback").unwrap(),
            "report_task_batch_grounded_workflow"
        );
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
    fn selected_import_and_builtin_fast_resolve_identical_routes() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        let leaf = include_bytes!("../../../profiles/fast.conf");
        let default = resolve(&settings).unwrap();
        let (name, _) = import_profile(&settings, "measured-fast.conf", leaf).unwrap();
        assert_eq!(resolve(&settings).unwrap(), default);
        crate::native::settings::save_agent_profile(
            &settings,
            &serde_json::json!({"agentProfile":name}),
        )
        .unwrap();
        assert_eq!(
            resolve(&settings).unwrap(),
            load_resolved(&settings, "fast").unwrap()
        );
        assert_eq!(resolve(&settings).unwrap().features.len(), FEATURES.len());
    }

    #[test]
    fn bundled_imports_preserve_every_v3_route() {
        let legacy = r#"version: 3
profiles:
  default:
    agents:
      task_refinement_preview: reference_aware_preview_workflow
      task_refinement_turn: refinement_turn_workflow
      task_reference_investigation: reference_aware_investigation_workflow
      knowledge_draft: knowledge_draft_workflow
      report_generation: report_generation_workflow
      capture_intake: capture_intake_workflow
      notepad_organization: notepad_organization_workflow
      task_conflict_review: task_conflict_review_workflow
      image_summary: image_summary_workflow
      task_history_distillation: task_history_distillation_workflow
      knowledge_revision: knowledge_revision_workflow
      report_cleanup: report_cleanup_workflow
      work_log_localization: work_log_localization_workflow
  fast:
    extends: default
    agents:
      task_refinement_preview: reference_aware_preview_fast_workflow
  lean_report:
    extends: default
    agents:
      report_generation: report_generation_lean_workflow
"#;
        assert_eq!(
            load_profiles(None).unwrap(),
            load_profiles(Some(legacy)).unwrap()
        );
        let manifest: ImportManifest = serde_yaml::from_str(DEFAULT_CONFIG).unwrap();
        let paths: BTreeSet<_> = manifest
            .profiles
            .values()
            .map(|p| p.import.as_str())
            .collect();
        assert_eq!(
            paths,
            BUILTIN_PROFILES.iter().map(|(path, _)| *path).collect()
        );
    }

    #[test]
    fn local_imports_overlay_inherit_reload_and_select() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        let directory = temp.path().join("profiles");
        fs::create_dir(&directory).unwrap();
        fs::write(temp.path().join("agents.conf"),
            "version: 4\nprofiles:\n  custom:\n    import: profiles/custom.conf\n  default:\n    import: profiles/default.conf").unwrap();
        fs::write(
            directory.join("default.conf"),
            "agents: {capture_intake: capture_distillation}",
        )
        .unwrap();
        let custom = directory.join("custom.conf");
        fs::write(&custom, "extends: fast\nagents: {}").unwrap();
        assert_eq!(
            available_profiles(&settings).unwrap(),
            ["capture_low_effort", "custom", "default", "fast", "fused_turn_compact", "history_alias", "knowledge_claim_compact", "knowledge_text_catalog", "latency_final", "latency_v2", "latency_v3", "lean_report", "preview_compact_facts"]
        );
        crate::native::settings::save_agent_profile(
            &settings,
            &serde_json::json!({"agentProfile":"custom"}),
        )
        .unwrap();
        let routes = resolve(&settings).unwrap();
        assert_eq!(routes.features["capture_intake"], "capture_distillation");
        assert!(routes.fast_preview_enabled().unwrap());
        fs::write(&custom, "extends: lean_report").unwrap();
        let routes = resolve(&settings).unwrap();
        assert!(!routes.fast_preview_enabled().unwrap());
        assert_eq!(
            routes.workflow("report_task").unwrap(),
            "report_task_lean_workflow"
        );
        fs::write(&custom, "extends: missing").unwrap();
        assert!(resolve(&settings)
            .unwrap_err()
            .contains("unknown inherited profile"));
        assert!(crate::native::settings::save_agent_profile(
            &settings,
            &serde_json::json!({"agentProfile":"default"})
        )
        .is_err());
        assert_eq!(
            crate::native::settings::agent_profile(&settings).unwrap(),
            "custom"
        );
    }

    #[test]
    fn imported_profiles_reject_invalid_manifest_paths_and_files() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        let manifest = temp.path().join("agents.conf");
        let leaf = temp.path().join("valid.conf");
        fs::write(&leaf, "agents: {}").unwrap();
        for (yaml, expected) in [
            (
                "version: 4\nprofiles: {a: {import: /valid.conf}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: ../valid.conf}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: profiles/../valid.conf}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: ./valid.conf}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: 'C:\\valid.conf'}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: other.yaml}}",
                "invalid relative",
            ),
            (
                "version: 4\nprofiles: {a: {import: missing.conf}}",
                "could not resolve profile import",
            ),
            (
                "version: 4\nprofiles: {a: {import: valid.conf}, b: {import: valid.conf}}",
                "duplicate profile import",
            ),
            (
                "version: 4\nprofiles: {a: {import: valid.conf}, a: {import: valid.conf}}",
                "duplicate",
            ),
            (
                "version: 4\nprofiles: {INVALID: {import: valid.conf}}",
                "invalid profile name",
            ),
            (
                "version: 4\nprofiles: {a: {import: valid.conf, agents: {}}}",
                "unknown field",
            ),
        ] {
            fs::write(&manifest, yaml).unwrap();
            let error = available_profiles(&settings).unwrap_err();
            assert!(
                error.contains(expected),
                "{yaml}: {error}; expected {expected}"
            );
        }
        fs::write(&manifest, "version: 4\nprofiles: {a: {import: valid.conf}}").unwrap();
        for (yaml, expected) in [
            ("import: valid.conf", "unknown field"),
            ("extends: a", "inheritance cycle"),
            ("agents: {report_verifier: report_verifier}", "unknown feature"),
            ("agents: {capture_intake: report_cleanup}", "incompatible"),
            ("agents: {capture_intake: capture_distillation, capture_intake: capture_distillation}", "duplicate"),
        ] {
            fs::write(&leaf, yaml).unwrap();
            let error = available_profiles(&settings).unwrap_err();
            assert!(error.contains(expected), "{yaml}: {error}; expected {expected}");
        }
        fs::write(&leaf, vec![b' '; MAX_CONFIG_BYTES as usize + 1]).unwrap();
        assert!(available_profiles(&settings)
            .unwrap_err()
            .contains("exceeds"));
        fs::write(&leaf, [0xff]).unwrap();
        assert!(available_profiles(&settings).unwrap_err().contains("UTF-8"));
    }

    #[cfg(unix)]
    #[test]
    fn imported_profiles_reject_symlink_escape_and_duplicate_alias() {
        let temp = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        let manifest = temp.path().join("agents.conf");
        let target = external.path().join("outside.conf");
        fs::write(&target, "agents: {}").unwrap();
        std::os::unix::fs::symlink(&target, temp.path().join("link.conf")).unwrap();
        fs::write(&manifest, "version: 4\nprofiles: {a: {import: link.conf}}").unwrap();
        assert!(available_profiles(&settings)
            .unwrap_err()
            .contains("escapes config directory"));
        fs::remove_file(temp.path().join("link.conf")).unwrap();
        let target = temp.path().join("valid.conf");
        fs::write(&target, "agents: {}").unwrap();
        std::os::unix::fs::symlink(&target, temp.path().join("link.conf")).unwrap();
        fs::write(
            &manifest,
            "version: 4\nprofiles: {a: {import: link.conf}, b: {import: valid.conf}}",
        )
        .unwrap();
        assert!(available_profiles(&settings)
            .unwrap_err()
            .contains("duplicate profile import"));
    }

    #[test]
    fn settings_import_implicitly_inherits_default_and_preserves_manual_configs() {
        for version in [1, 2, 3, 4] {
            let temp = tempfile::tempdir().unwrap();
            let settings = temp.path().join("settings.json");
            let manual = temp.path().join("agents.conf");
            let yaml = if version == 4 {
                fs::write(temp.path().join("manual.conf"), "agents: {}").unwrap();
                "version: 4\nprofiles: {manual: {import: manual.conf}}".to_owned()
            } else {
                format!("version: {version}\nprofiles: {{manual: {{extends: default}}}}")
            };
            fs::write(&manual, &yaml).unwrap();
            let before = load_resolved(&settings, "default").unwrap();
            let leaf = b"agents: {capture_intake: capture_distillation}";
            let (name, profiles) = import_profile(&settings, "my-profile.conf", leaf).unwrap();
            assert_eq!(name, "my-profile");
            assert!(profiles.contains(&name));
            assert!(profiles.contains(&"manual".to_string()));
            assert_eq!(fs::read_to_string(&manual).unwrap(), yaml);
            assert_eq!(
                fs::read(temp.path().join("imported-profiles/my-profile.conf")).unwrap(),
                leaf
            );
            assert!(!settings.exists());
            let actual = load_resolved(&settings, &name).unwrap();
            let mut expected = before.clone();
            expected
                .features
                .insert("capture_intake".into(), "capture_distillation".into());
            assert_eq!(actual, expected);
            assert_eq!(resolve(&settings).unwrap(), before);
            crate::native::settings::save_agent_profile(
                &settings,
                &serde_json::json!({"agentProfile":name}),
            )
            .unwrap();
            assert_eq!(resolve(&settings).unwrap(), actual);
            // Reload solely from persisted files; the explicit parent still
            // inherits the remaining 13-feature map.
            let (child, _) = import_profile(&settings, "child.conf", b"extends: my-profile\nagents: {task_refinement_preview: reference_aware_preview_fast_workflow}").unwrap();
            assert!(load_resolved(&settings, &child)
                .unwrap()
                .fast_preview_enabled()
                .unwrap());
            assert_eq!(
                load_resolved(&settings, &child).unwrap().features["capture_intake"],
                "capture_distillation"
            );
            assert_eq!(resolve(&settings).unwrap(), actual);
        }
    }

    #[test]
    fn settings_import_rejects_invalid_without_mutation_and_protects_names() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        let valid = b"agents: {}";
        for (name, bytes) in [
            ("default.conf", valid.as_slice()),
            ("fast.conf", valid.as_slice()),
            ("../intruder.conf", valid.as_slice()),
            ("CON.conf", valid.as_slice()),
            ("con.conf", valid.as_slice()),
            ("bad.yaml", valid.as_slice()),
            ("bad.conf", b"version: 4\nprofiles: {}"),
            ("bad.conf", b"import: ../outside.conf"),
            ("bad.conf", b"extends: bad"),
            ("bad.conf", b"extends: missing"),
            ("bad.conf", b"agents: {report_verifier: report_verifier}"),
            ("bad.conf", b"agents: {capture_intake: report_cleanup}"),
            ("bad.conf", b"agents: {capture_intake: missing}"),
            ("bad.conf", b"agents: {capture_intake: null}"),
            ("bad.conf", b"agents: {capture_intake: capture_distillation, capture_intake: capture_distillation}"),
            ("bad.conf", &[0xff]),
        ] {
            assert!(import_profile(&settings, name, bytes).is_err(), "{name}: {:?}", bytes);
            assert!(!temp.path().join(MANAGED_REGISTRY).exists());
            assert!(!temp.path().join(MANAGED_DIRECTORY).exists());
        }
        assert!(import_profile(
            &settings,
            "bad.conf",
            &vec![b' '; MAX_CONFIG_BYTES as usize + 1]
        )
        .is_err());
        fs::write(
            temp.path().join("agents.conf"),
            "version: 3\nprofiles: {manual: {agents: {}}}",
        )
        .unwrap();
        assert!(import_profile(&settings, "manual.conf", valid).is_err());
        import_profile(&settings, "example.conf", valid).unwrap();
        let registry = fs::read(temp.path().join(MANAGED_REGISTRY)).unwrap();
        let existing = temp.path().join("imported-profiles/example.conf");
        assert!(import_profile(&settings, "example.conf", b"extends: fast").is_err());
        assert_eq!(fs::read(existing).unwrap(), valid);
        assert_eq!(
            fs::read(temp.path().join(MANAGED_REGISTRY)).unwrap(),
            registry
        );
        assert_eq!(
            resolve(&settings).unwrap(),
            load_resolved(&settings, "default").unwrap()
        );
    }

    #[test]
    fn local_v1_override_migrates_in_memory_and_v2_uses_one_agent_map() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        assert_eq!(
            available_profiles(&settings).unwrap(),
            ["capture_low_effort", "default", "fast", "fused_turn_compact", "history_alias", "knowledge_claim_compact", "knowledge_text_catalog", "latency_final", "latency_v2", "latency_v3", "lean_report", "preview_compact_facts"]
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
            ["capture_low_effort", "default", "fast", "fused_turn_compact", "history_alias", "knowledge_claim_compact", "knowledge_text_catalog", "latency_final", "latency_v2", "latency_v3", "lean_report", "mid", "office", "preview_compact_facts", "simple"]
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
            "knowledge_draft_compact_workflow"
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
        let combined = &profiles["latency_v2"];
        let mut combined_expected = profiles["fast"].features.clone();
        for (feature, workflow) in [
            ("task_refinement_preview", "reference_aware_preview_prefetch_workflow"),
            ("knowledge_draft", "knowledge_draft_text_catalog_workflow"),
            ("task_history_distillation", "task_history_distillation_alias_workflow"),
        ] { combined_expected.insert(feature.into(), workflow.into()); }
        assert_eq!(combined.features.len(), FEATURES.len());
        assert_eq!(combined.features, combined_expected);
        let compact = &profiles["latency_v3"];
        let mut expected = combined.features.clone();
        expected.insert("task_refinement_preview".into(), "reference_aware_preview_compact_workflow".into());
        assert_eq!(compact.features, expected);
        assert!(compact.compact_preview_wire_enabled().unwrap());
        assert!(!combined.compact_preview_wire_enabled().unwrap());
        let facts=&profiles["preview_compact_facts"];
        let mut expected=combined.features.clone();expected.insert("task_refinement_preview".into(),"reference_aware_preview_compact_facts_workflow".into());assert_eq!(facts.features,expected);
        assert!(facts.compact_preview_facts_enabled().unwrap());assert!(!compact.compact_preview_facts_enabled().unwrap());
        let fused=&profiles["fused_turn_compact"];
        let mut expected=combined.features.clone();expected.insert("task_refinement_turn".into(),"refinement_turn_compact_workflow".into());assert_eq!(fused.features,expected);
        let claim_compact = &profiles["knowledge_claim_compact"];
        let mut expected = combined.features.clone();
        expected.insert("knowledge_draft".into(), "knowledge_draft_claim_compact_workflow".into());
        assert_eq!(claim_compact.features, expected);
        assert!(!claim_compact.compact_preview_wire_enabled().unwrap());
        let low = &profiles["capture_low_effort"];
        let mut expected = combined.features.clone();
        expected.insert("capture_intake".into(), "capture_intake_low_effort_workflow".into());
        assert_eq!(low.features, expected);
        assert_eq!(combined.agents, low.agents);
        assert_eq!(low.transport.len(), 2);
        assert_eq!(default.transport("wiki_chat").reasoning_effort, Some(super::super::workflow::ReasoningEffort::Low));
        assert_eq!(low.transport("capture_distillation").reasoning_effort, Some(super::super::workflow::ReasoningEffort::Low));
        assert!(profiles.iter().filter(|(id, _)| !matches!(id.as_str(), "capture_low_effort" | "latency_final")).all(|(_, routes)| routes.transport.len()==1 && routes.transport("wiki_chat").reasoning_effort==Some(super::super::workflow::ReasoningEffort::Low)));
        let final_profile = &profiles["latency_final"];
        let mut expected = combined.features.clone();
        expected.insert("task_refinement_preview".into(), "reference_aware_preview_compact_facts_workflow".into());
        expected.insert("task_refinement_turn".into(), "refinement_turn_compact_workflow".into());
        expected.insert("capture_intake".into(), "capture_intake_low_effort_workflow".into());
        assert_eq!(final_profile.features, expected);
        assert_eq!(final_profile.features.len(), FEATURES.len());
        assert_eq!(final_profile.transport, low.transport);
        assert_eq!(final_profile.features["knowledge_draft"], "knowledge_draft_text_catalog_workflow");
        let history = &profiles["history_alias"];
        let mut history_expected = profiles["fast"].features.clone();
        history_expected.insert("task_history_distillation".into(), "task_history_distillation_alias_workflow".into());
        assert_eq!(history.features, history_expected);
        assert_eq!(history.atomic_agent("run_report_distillation").unwrap(), profiles["fast"].atomic_agent("run_report_distillation").unwrap());
        let catalog = &profiles["knowledge_text_catalog"];
        let mut expected = profiles["fast"].features.clone();
        expected.insert("knowledge_draft".into(), "knowledge_draft_text_catalog_workflow".into());
        assert_eq!(catalog.features, expected);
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
