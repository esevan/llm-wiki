//! Versioned native operation contracts use checked-in JSON Schema Objects.
//! Native domain/source/transaction invariants remain enforced by their owners.
use super::ResponseKind;
use crate::workflow_foundation::{OperationKind, PromptId};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    sync::OnceLock,
};

const CONTRACTS: &str = include_str!("../../../operation-contracts.yaml");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    json_schema_dialect: String,
    operations: BTreeMap<String, OperationContract>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OperationContract {
    pub version: u32,
    pub operation_kind: Option<OperationKind>,
    pub input: InputSpec,
    pub output: OutputSpec,
    pub disabled_output: Option<Value>,
    #[serde(default)]
    pub supported_tools: BTreeMap<String, Vec<String>>,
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
    pub schema_name: Option<String>,
    pub schema: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutputSpec {
    pub format: ResponseKind,
    pub schema_name: String,
    pub schema: Value,
    #[serde(default)]
    pub native_required: Vec<String>,
    #[serde(default)]
    pub schema_variants: BTreeMap<String, Value>,
}

impl OperationContract {
    pub(crate) fn tool_available(&self,name:&str,scopes:Option<&[&str]>)->bool {
        self.supported_tools.get(name).is_some_and(|allowed|scopes.is_none_or(|enabled| allowed.iter().any(|scope|enabled.contains(&scope.as_str()))))
    }
}

fn required(schema: &Value) -> Vec<String> {
    schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|field| field.as_str().map(str::to_owned))
        .collect()
}

impl InputSpec {
    pub(crate) fn required(&self) -> Vec<String> {
        required(&self.schema)
    }
}
impl OutputSpec {
    pub(crate) fn required(&self) -> Vec<String> {
        if self.format == ResponseKind::JsonSchema {
            self.native_required.clone()
        } else {
            required(&self.schema)
        }
    }
}

fn valid_fields(fields: &[String]) -> bool {
    let mut unique = HashSet::new();
    fields.iter().all(|field| {
        !field.is_empty()
            && field.split('.').all(|segment| !segment.is_empty())
            && unique.insert(field)
    })
}

// This validator deliberately supports the checked-in subset only. Reject
// unsupported schema keywords at initialization instead of silently treating
// unimplemented validation rules as annotations.
fn schema_well_formed(root: &Value, schema: &Value) -> bool {
    let Some(fields) = schema.as_object() else {
        return false;
    };
    const KEYS: &[&str] = &[
        "type",
        "properties",
        "required",
        "items",
        "enum",
        "anyOf",
        "$ref",
        "$defs",
        "additionalProperties",
        "description",
        "title",
        "minLength",
        "maxLength",
        "minItems",
        "maxItems",
        "pattern",
        "minimum",
        "maximum",
    ];
    if fields.keys().any(|key| !KEYS.contains(&key.as_str())) {
        return false;
    }
    let valid_type = |ty: &str| {
        [
            "object", "array", "string", "boolean", "integer", "number", "null",
        ]
        .contains(&ty)
    };
    if let Some(types) = fields.get("type") {
        if let Some(ty) = types.as_str() {
            if !valid_type(ty) {
                return false;
            }
        } else if !types.as_array().is_some_and(|list| {
            !list.is_empty() && list.iter().all(|v| v.as_str().is_some_and(valid_type))
        }) {
            return false;
        }
    }
    if let Some(reference) = fields.get("$ref") {
        if !reference
            .as_str()
            .and_then(|r| r.strip_prefix('#'))
            .is_some_and(|r| root.pointer(r).is_some_and(Value::is_object))
        {
            return false;
        }
    }
    if let Some(req) = fields.get("required") {
        if !req.as_array().is_some_and(|a| {
            a.iter().all(|k| {
                k.as_str()
                    .is_some_and(|name| schema["properties"].get(name).is_some())
            }) && valid_fields(&required(schema))
        }) {
            return false;
        }
    }
    for key in ["properties", "$defs"] {
        if let Some(value) = fields.get(key) {
            if !value
                .as_object()
                .is_some_and(|map| map.values().all(|child| schema_well_formed(root, child)))
            {
                return false;
            }
        }
    }
    for key in ["items", "additionalProperties"] {
        if let Some(child) = fields.get(key) {
            if !(key == "additionalProperties" && child.is_boolean())
                && !schema_well_formed(root, child)
            {
                return false;
            }
        }
    }
    if let Some(options) = fields.get("anyOf") {
        if !options.as_array().is_some_and(|options| {
            !options.is_empty() && options.iter().all(|child| schema_well_formed(root, child))
        }) {
            return false;
        }
    }
    fields
        .get("pattern")
        .is_none_or(|pattern| pattern.as_str() == Some("\\S"))
}

fn load() -> Result<BTreeMap<String, OperationContract>, String> {
    let manifest: Manifest = serde_yaml::from_str(CONTRACTS).map_err(|e| e.to_string())?;
    if manifest.version != 2
        || manifest.json_schema_dialect != "https://json-schema.org/draft/2020-12/schema"
        || manifest.operations.is_empty()
    {
        return Err("unsupported operation contract manifest".into());
    }
    for (id, spec) in &manifest.operations {
        let formats_match = match spec.output.format {
            ResponseKind::JsonSchema => {
                spec.input.format == InputFormat::Context
                    && spec.operation_kind.is_some()
                    && spec.output.schema_name.parse::<PromptId>().is_ok()
            }
            ResponseKind::JsonObject => {
                spec.input.format == InputFormat::Context
                    && spec.output.schema_name == "json_object"
            }
            ResponseKind::StreamText => {
                spec.input.format == InputFormat::Messages
                    && spec.output.schema_name == "stream_text"
            }
            ResponseKind::NativeWorkflow => {
                spec.input.format == InputFormat::Native
                    && spec
                        .input
                        .schema_name
                        .as_ref()
                        .is_some_and(|s| super::valid_id(s))
                    && super::valid_id(&spec.output.schema_name)
            }
        };
        if !super::valid_id(id)
            || spec.version == 0
            || !formats_match
            || !schema_well_formed(&spec.input.schema, &spec.input.schema)
            || !schema_well_formed(&spec.output.schema, &spec.output.schema)
            || spec
                .output
                .schema_variants
                .values()
                .any(|schema| !schema_well_formed(schema, schema))
            || !valid_fields(&spec.output.native_required)
            || (!spec.supported_tools.is_empty() && spec.output.format != ResponseKind::JsonObject)
            || spec.supported_tools.iter().any(|(tool, scopes)| !super::valid_id(tool) || scopes.is_empty() || !scopes.iter().all(|scope|super::valid_id(scope)) || !valid_fields(scopes))
            || spec.disabled_output.as_ref().is_some_and(|value| {
                spec.output.format != ResponseKind::JsonObject
                    || crate::workflow_foundation::structured_output::validate_shape(
                        &spec.output.schema,
                        &spec.output.schema,
                        value,
                        "",
                        false,
                    )
                    .is_err()
                    || value.as_object().is_none_or(|fields| {
                        !fields
                            .values()
                            .all(|v| v.as_array().is_some_and(Vec::is_empty))
                    })
            })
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
pub(crate) fn for_prompt(id: PromptId) -> &'static OperationContract {
    let key = if id == PromptId::KnowledgeDraft {
        "knowledge_draft_generation"
    } else {
        id.as_str()
    };
    all().get(key).expect("missing native prompt contract")
}

pub(crate) fn validate_input(spec: &InputSpec, input: &Value) -> Result<(), String> {
    crate::workflow_foundation::structured_output::validate_shape(
        &spec.schema,
        &spec.schema,
        input,
        "",
        false,
    )
    .map_err(|e| format!("invalid agent input: {e}"))
}
pub(crate) fn validate_output(spec: &OutputSpec, output: &Value) -> Result<(), String> {
    crate::workflow_foundation::structured_output::validate_shape(
        &spec.schema,
        &spec.schema,
        output,
        "",
        false,
    )
}

// Native serde DTOs continue to enforce application semantics. This test-only
// drift check compares the declared wire property/type/nullability structure
// against actual Rust types; intentionally stricter provider enums/required
// fields are permitted because existing native omission recovery is explicit.
#[cfg(test)]
pub(crate) fn assert_native_shape<T: schemars::JsonSchema>(operation: &str) {
    let native = serde_json::to_value(schemars::schema_for!(T)).unwrap();
    let wire = &all().get(operation).unwrap().output.schema;
    fn compare(native_root: &Value, wire_root: &Value, native: &Value, wire: &Value, path: &str) {
        let resolve = |root: &Value, node: &Value| -> Value {
            node.get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix('#'))
                .and_then(|r| root.pointer(r))
                .unwrap_or(node)
                .clone()
        };
        let native = resolve(native_root, native);
        let wire = resolve(wire_root, wire);
        // The explicit distillation codec accepts nullable values for known
        // unused targets and removes those before the typed native decoder.
        if path.ends_with(".expectedTargetRevisions") {
            assert_eq!(native["type"], "object");
            assert_eq!(wire["type"], "object");
            assert!(wire["additionalProperties"].is_object());
            return;
        }
        assert_eq!(
            native["type"],
            wire["type"],
            "{operation_placeholder} {path}: type/nullability drift",
            operation_placeholder = "native shape"
        );
        if let Some(fields) = native["properties"].as_object() {
            let declared = wire["properties"]
                .as_object()
                .unwrap_or_else(|| panic!("{path}: missing schema properties"));
            assert_eq!(
                fields.keys().collect::<Vec<_>>(),
                declared.keys().collect::<Vec<_>>(),
                "{path}: field drift"
            );
            let required = required(&wire);
            assert!(
                super::contracts::required(&native)
                    .iter()
                    .all(|k| required.contains(k)),
                "{path}: native-required property not declared"
            );
            for (name, n) in fields {
                compare(
                    native_root,
                    wire_root,
                    n,
                    &declared[name],
                    &format!("{path}.{name}"),
                );
            }
        }
        if let Some(item) = native.get("items") {
            compare(
                native_root,
                wire_root,
                item,
                &wire["items"],
                &format!("{path}[]"),
            );
        }
        if let Some(options) = native["anyOf"].as_array() {
            let choices = wire["anyOf"]
                .as_array()
                .unwrap_or_else(|| panic!("{path}: variant drift"));
            assert_eq!(options.len(), choices.len(), "{path}: variant count");
            for (a, b) in options.iter().zip(choices) {
                compare(native_root, wire_root, a, b, path);
            }
        }
        if let Some(values) = native["enum"].as_array() {
            assert_eq!(
                Some(values),
                wire["enum"].as_array(),
                "{path}: native enum drift"
            );
        }
    }
    compare(&native, wire, &native, wire, operation);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn derived_native_types_match_canonical_wire_shapes() {
        assert_native_shape::<crate::native::knowledge_distillation::GenerationResult>(
            "knowledge_draft_generation",
        );
        assert_native_shape::<crate::native::knowledge_revision_chat::Reply>(
            "knowledge_revision_chat",
        );
        assert_native_shape::<crate::domain::knowledge_archive::Organization>(
            "knowledge_archive_proposal",
        );
        for operation in [
            "run_report_distillation",
            "work_log_distillation",
            "task_journey_increment",
        ] {
            assert_native_shape::<crate::application::task_distillation_service::DistillationResult>(
                operation,
            );
        }
        for id in [PromptId::KnowledgeDraft, PromptId::KnowledgeRevisionChat] {
            let schema = &for_prompt(id).output.schema;
            assert_eq!(
                schema["$defs"]["QualityFinding"]["properties"]["severity"]["enum"],
                serde_json::json!(
                    crate::native::knowledge_distillation::QUALITY_FINDING_SEVERITIES
                )
            );
        }
    }
}
