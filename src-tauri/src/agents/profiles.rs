//! Versioned profile routing. Settings select one profile; configuration may only
//! choose IDs already registered for the same native contract.
use super::{agent_contract, workflow_declaration, AgentKind};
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
    agents: BTreeMap<String, String>,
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
    if !matches!(config.version, 1 | 2) {
        return Err(format!(
            "agents.conf ({location}): unsupported version {}; expected 1 or 2",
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
            return Err(format!("agents.conf ({location}): version 2 uses only agents; workflows is a version 1 field"));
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
fn agent_compatible(slot: &str, baseline_id: &str, candidate: &str) -> Result<bool, String> {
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
        if !agent_compatible(slot, baseline, candidate)? {
            return Err(format!(
                "agents.conf: profile '{name}' agent '{candidate}' is incompatible with operation '{slot}'"
            ));
        }
        routes.agents.insert(slot.clone(), candidate.clone());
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
    fn bundled_routes_select_atomic_or_workflow_agents_and_fast_changes_only_preview() {
        let profiles = load_profiles(None).unwrap();
        let default = &profiles["default"];
        let fast = &profiles["fast"];
        assert_eq!(default.agents.len(), super::super::BUILTIN_AGENTS.len() - 1); // Fast variant
        for &(id, _, prompt) in super::super::BUILTIN_AGENTS {
            if prompt.is_some() {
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
        assert_eq!(available_profiles(&settings).unwrap(), ["default", "fast"]);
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
            ["default", "fast", "mid", "office", "simple"]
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
