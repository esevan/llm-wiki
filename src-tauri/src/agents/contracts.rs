//! Native operation contracts are independent of the chosen agent and its prompt version.
use super::ResponseKind;
use crate::workflow_foundation::OperationKind;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    sync::OnceLock,
};

const CONTRACTS: &str = include_str!("../../../operation-contracts.yaml");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    operations: BTreeMap<String, OperationContract>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OperationContract {
    pub version: u32,
    pub prompt_template: Option<String>,
    pub operation_kind: Option<OperationKind>,
    pub input: InputSpec,
    pub output: OutputSpec,
    pub disabled_output: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum InputFormat {
    Context,
    Messages,
    Native,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InputSpec {
    pub format: InputFormat,
    pub schema: Option<String>,
    pub required: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutputSpec {
    pub format: ResponseKind,
    pub schema: String,
    pub required: Vec<String>,
}

fn valid_fields(fields: &[String]) -> bool {
    let mut unique = HashSet::new();
    fields.iter().all(|field| {
        !field.is_empty()
            && field.split('.').all(|segment| !segment.is_empty())
            && unique.insert(field)
    })
}

fn load() -> Result<BTreeMap<String, OperationContract>, String> {
    let manifest: Manifest = serde_yaml::from_str(CONTRACTS).map_err(|e| e.to_string())?;
    if manifest.version != 1 || manifest.operations.is_empty() {
        return Err("unsupported operation contract manifest".into());
    }
    for (id, spec) in &manifest.operations {
        let formats_match = match spec.output.format {
            ResponseKind::JsonSchema => {
                spec.input.format == InputFormat::Context
                    && spec.operation_kind.is_some()
                    && spec
                        .output
                        .schema
                        .parse::<crate::workflow_foundation::PromptId>()
                        .is_ok()
            }
            ResponseKind::JsonObject => {
                spec.input.format == InputFormat::Context && spec.output.schema == "json_object"
            }
            ResponseKind::StreamText => {
                spec.input.format == InputFormat::Messages && spec.output.schema == "stream_text"
            }
            ResponseKind::NativeWorkflow => {
                spec.input.format == InputFormat::Native
                    && spec
                        .input
                        .schema
                        .as_ref()
                        .is_some_and(|s| super::valid_id(s))
                    && super::valid_id(&spec.output.schema)
            }
        };
        if !super::valid_id(id)
            || spec.version == 0
            || !formats_match
            || !valid_fields(&spec.input.required)
            || !valid_fields(&spec.output.required)
            || spec.disabled_output.as_ref().is_some_and(|value| {
                spec.output.format != ResponseKind::JsonObject
                    || value.as_object().is_none_or(|fields| {
                        !spec
                            .output
                            .required
                            .iter()
                            .all(|key| fields.contains_key(key))
                            || !fields
                                .values()
                                .all(|v| v.as_array().is_some_and(Vec::is_empty))
                    })
            })
            || match spec.output.format {
                ResponseKind::NativeWorkflow => spec.prompt_template.is_some(),
                _ => spec
                    .prompt_template
                    .as_ref()
                    .is_none_or(|text| text.matches("{{agent}}").count() != 1),
            }
        {
            return Err(format!("invalid operation contract: {id}"));
        }
    }
    Ok(manifest.operations)
}

pub(crate) fn all() -> &'static BTreeMap<String, OperationContract> {
    static CATALOG: OnceLock<BTreeMap<String, OperationContract>> = OnceLock::new();
    CATALOG.get_or_init(|| load().expect("invalid embedded operation contracts"))
}

pub(crate) fn get(id: &str, version: u32) -> Result<&'static OperationContract, String> {
    let contract = all()
        .get(id)
        .ok_or_else(|| format!("unknown operation contract: {id}"))?;
    if contract.version != version {
        return Err(format!(
            "incompatible operation contract version: {id}@{version}"
        ));
    }
    Ok(contract)
}
