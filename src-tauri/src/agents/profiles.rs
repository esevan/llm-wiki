//! Versioned profile routing. Settings select one profile; configuration may only
//! choose IDs already registered for the same native contract.
use super::definition;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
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
    workflows: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AgentRoutes {
    agents: BTreeMap<String, String>,
    workflows: BTreeMap<String, String>,
}

impl AgentRoutes {
    pub(crate) fn workflow(&self, slot: &str) -> Result<&str, String> {
        self.workflows
            .get(slot)
            .map(String::as_str)
            .ok_or_else(|| format!("agents.conf: unknown workflow operation '{slot}'"))
    }

    /// Resolve a logical workflow operation to its embedded, allowlisted YAML.
    /// The caller still supplies and verifies the compatible native handlers.
    pub(crate) fn workflow_declaration(&self, slot: &str) -> Result<&'static str, String> {
        let declaration = match self.workflow(slot)? {
            "knowledge_draft" => include_str!("../../../workflows/knowledge_draft.yaml"),
            "reference_aware_investigation" => {
                include_str!("../../../workflows/reference_aware_investigation.yaml")
            }
            "reference_aware_preview" => {
                include_str!("../../../workflows/reference_aware_preview.yaml")
            }
            "reference_aware_preview_fast" => {
                include_str!("../../../workflows/reference_aware_preview_fast.yaml")
            }
            "refinement_turn" => include_str!("../../../workflows/refinement_turn.yaml"),
            "report_generation" => include_str!("../../../workflows/report_generation.yaml"),
            "report_task" => include_str!("../../../workflows/report_task.yaml"),
            id => return Err(format!("agents.conf: unregistered workflow '{id}'")),
        };
        Ok(declaration)
    }

    pub(crate) fn agent(&self, slot: &str) -> Result<&str, String> {
        self.agents
            .get(slot)
            .map(String::as_str)
            .ok_or_else(|| format!("agents.conf: unknown agent operation '{slot}'"))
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
    let config: Config =
        serde_yaml::from_str(text).map_err(|e| format!("agents.conf ({location}): {e}"))?;
    if config.version != 1 {
        return Err(format!(
            "agents.conf ({location}): unsupported version {}; expected 1",
            config.version
        ));
    }
    if config.profiles.len() > MAX_PROFILES {
        return Err(format!(
            "agents.conf ({location}): at most {MAX_PROFILES} profiles are allowed"
        ));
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
        profile.workflows.extend(incoming.workflows);
    }
    if builtin.profiles.len() > MAX_PROFILES {
        return Err(format!(
            "agents.conf: at most {MAX_PROFILES} profiles are allowed after overrides"
        ));
    }
    Ok(())
}

/// The allowed native workflow IDs per logical operation. A configuration file
/// cannot point at arbitrary workflow source files or introduce native handlers.
fn workflow_compatible(slot: &str, workflow: &str) -> bool {
    match slot {
        "reference_aware_preview" => matches!(
            workflow,
            "reference_aware_preview" | "reference_aware_preview_fast"
        ),
        "knowledge_draft"
        | "reference_aware_investigation"
        | "refinement_turn"
        | "report_generation"
        | "report_task" => workflow == slot,
        _ => false,
    }
}

fn field_contract_equal(a: &[String], b: &[String]) -> bool {
    a.iter().collect::<HashSet<_>>() == b.iter().collect::<HashSet<_>>()
}

fn agent_compatible(default_agent: &str, candidate: &str) -> Result<bool, String> {
    let baseline = definition(default_agent).map_err(|e| format!("agents.conf: {e}"))?;
    let replacement = definition(candidate).map_err(|e| format!("agents.conf: {e}"))?;
    Ok(baseline.response == replacement.response
        && baseline.schema == replacement.schema
        && baseline.operation_kind == replacement.operation_kind
        && field_contract_equal(&baseline.required_input, &replacement.required_input)
        && field_contract_equal(&baseline.required_output, &replacement.required_output)
        // Existing workflow consumers bind the concrete PromptId/version to
        // durable provenance, while raw consumers have native semantic checks
        // beyond field names. Do not advertise unsupported individual aliases.
        // Compatible workflow variants can select a different typed agent and
        // persist its actual identity, as Fast refinement does.
        && baseline.id == replacement.id)
}

fn inherited_routes(
    profiles: &BTreeMap<String, Profile>,
    defaults: &AgentRoutes,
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

    // The embedded default is the immutable contract baseline. Non-default
    // profiles without an explicit parent inherit the effective default.
    let mut routes = if let Some(parent) = profile.extends.as_deref() {
        inherited_routes(profiles, defaults, parent, stack, resolved)?
    } else if name != "default" {
        inherited_routes(profiles, defaults, "default", stack, resolved)?
    } else {
        defaults.clone()
    };
    for (slot, candidate) in &profile.agents {
        let baseline = defaults.agents.get(slot).ok_or_else(|| {
            format!("agents.conf: profile '{name}' has unknown agent operation '{slot}'")
        })?;
        if !agent_compatible(baseline, candidate)? {
            return Err(format!(
                "agents.conf: profile '{name}' agent '{candidate}' is incompatible with operation '{slot}'"
            ));
        }
        routes.agents.insert(slot.clone(), candidate.clone());
    }
    for (slot, candidate) in &profile.workflows {
        if !defaults.workflows.contains_key(slot) {
            return Err(format!(
                "agents.conf: profile '{name}' has unknown workflow operation '{slot}'"
            ));
        }
        if !workflow_compatible(slot, candidate) {
            return Err(format!(
                "agents.conf: profile '{name}' workflow '{candidate}' is incompatible with operation '{slot}'"
            ));
        }
        routes.workflows.insert(slot.clone(), candidate.clone());
    }
    stack.pop();
    resolved.insert(name.into(), routes.clone());
    Ok(routes)
}

fn load_profiles(config_override: Option<&str>) -> Result<BTreeMap<String, AgentRoutes>, String> {
    let mut config = parse(DEFAULT_CONFIG, "built-in")?;
    let embedded_default = config
        .profiles
        .get("default")
        .ok_or_else(|| "agents.conf: built-in default profile missing".to_string())?;
    let defaults = AgentRoutes {
        agents: embedded_default.agents.clone(),
        workflows: embedded_default.workflows.clone(),
    };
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
    fn bundled_defaults_route_every_catalog_agent_and_fast_only_changes_preview_workflow() {
        let profiles = load_profiles(None).unwrap();
        let default = &profiles["default"];
        let fast = &profiles["fast"];
        assert_eq!(default.agents.len(), super::super::BUILTIN_AGENTS.len());
        for &(id, _, _) in super::super::BUILTIN_AGENTS {
            assert_eq!(default.agent(id).unwrap(), id);
        }
        assert_eq!(default.agents, fast.agents);
        assert_eq!(
            default.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview"
        );
        assert_eq!(
            fast.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview_fast"
        );
        let mut other = fast.workflows.clone();
        other.insert(
            "reference_aware_preview".into(),
            "reference_aware_preview".into(),
        );
        assert_eq!(default.workflows, other);
        assert!(default
            .workflow_declaration("reference_aware_preview")
            .unwrap()
            .contains("id: reference_aware_preview"));
        assert!(fast
            .workflow_declaration("reference_aware_preview")
            .unwrap()
            .contains("id: reference_aware_preview_fast"));
    }

    #[test]
    fn local_overrides_inherit_and_are_read_next_to_settings() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings.json");
        assert_eq!(available_profiles(&settings).unwrap(), ["default", "fast"]);
        std::fs::write(
            temp.path().join("agents.conf"),
            r#"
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
"#,
        )
        .unwrap();
        assert_eq!(
            available_profiles(&settings).unwrap(),
            ["default", "fast", "mid", "office", "simple"]
        );
        let office = load_resolved(&settings, "office").unwrap();
        assert_eq!(
            office.workflow("reference_aware_preview").unwrap(),
            "reference_aware_preview"
        );
        assert_eq!(office.agent("report_writer").unwrap(), "report_writer");
        assert_eq!(
            load_resolved(&settings, "simple").unwrap().workflows,
            load_resolved(&settings, "default").unwrap().workflows
        );
        assert!(load_resolved(&settings, "unknown")
            .unwrap_err()
            .contains("unknown selected profile"));
    }

    #[test]
    fn rejects_malformed_unknown_and_incompatible_routes_and_inheritance() {
        for (yaml, expected) in [
            ("version: 99\nprofiles: {}", "unsupported version"),
            ("version: 1\nprofiles: []", "invalid type"),
            ("version: 1\nunknown: true\nprofiles: {}", "unknown field"),
            ("version: 1\nprofiles:\n  broken:\n    extends: missing", "unknown inherited profile"),
            ("version: 1\nprofiles:\n  a:\n    extends: b\n  b:\n    extends: a", "inheritance cycle"),
            ("version: 1\nprofiles:\n  broken:\n    agents: {missing: report_writer}", "unknown agent operation"),
            ("version: 1\nprofiles:\n  broken:\n    agents: {report_writer: missing}", "unknown agent"),
            ("version: 1\nprofiles:\n  broken:\n    agents: {report_writer: work_preview_finalizer}", "incompatible"),
            ("version: 1\nprofiles:\n  broken:\n    agents: {report_writer: report_cleanup}", "incompatible"),
            ("version: 1\nprofiles:\n  broken:\n    agents: {capture_assistance: completed_solution_chat}", "incompatible"),
            ("version: 1\nprofiles:\n  broken:\n    workflows: {missing: report_generation}", "unknown workflow operation"),
            ("version: 1\nprofiles:\n  broken:\n    workflows: {report_generation: reference_aware_preview_fast}", "incompatible"),
            ("version: 1\nprofiles:\n  broken:\n    workflows: {reference_aware_preview: ../../script}", "incompatible"),
        ] {
            let error = load_profiles(Some(yaml)).unwrap_err();
            assert!(error.contains(expected), "{error}; expected {expected}");
        }
    }
}
