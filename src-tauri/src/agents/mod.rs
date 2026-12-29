//! Built-in declarative agents; typed schemas and workflow side effects remain native.
use crate::workflow_foundation::{OperationKind, PromptDefinition, PromptId};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, path::Path, sync::OnceLock};
use tokio_util::sync::CancellationToken;

pub(crate) mod profiles;
mod structured;
pub(crate) mod workflow;
#[cfg(test)]
pub(crate) use structured::provider_content;
pub(crate) use structured::{
    provider_json, provider_json_with_images, provider_json_with_images_measured,
    provider_json_with_images_tracked,
};

include!(concat!(env!("OUT_DIR"), "/agent_assets.rs"));

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResponseKind {
    JsonSchema,
    JsonObject,
    StreamText,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentDefinition {
    pub(crate) id: String,
    pub(crate) version: u32,
    pub(crate) model_task: String,
    pub(crate) response: ResponseKind,
    pub(crate) schema: String,
    #[serde(default)]
    operation_kind: Option<OperationKind>,
    pub(crate) required_input: Vec<String>,
    pub(crate) required_output: Vec<String>,
    #[serde(default)]
    prompt_policy: Option<String>,
    #[serde(default)]
    pub(crate) policies: Vec<String>,
    #[serde(default)]
    wire_policy: Option<String>,
    #[serde(default)]
    pub(crate) user_profile: bool,
}

struct Agent {
    definition: AgentDefinition,
    instructions: &'static str,
    typed: Option<PromptDefinition>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn trim_file_ending(content: &'static str) -> &'static str {
    content.strip_suffix('\n').unwrap_or(content)
}

pub(crate) fn policy(id: &str) -> Result<&'static str, String> {
    BUILTIN_POLICIES
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, content)| {
            // These framing policies delimit appended data with a final newline.
            if matches!(id, "context_boundary" | "user_profile") {
                *content
            } else {
                trim_file_ending(content)
            }
        })
        .ok_or_else(|| format!("unknown agent policy: {id}"))
}

fn static_fields(fields: &[String]) -> &'static [&'static str] {
    // Catalog initializes once and lives for the process, matching the existing
    // static PromptDefinition API and persisted PromptId contracts.
    let fields: Vec<&'static str> = fields
        .iter()
        .map(|value| &*Box::leak(value.clone().into_boxed_str()))
        .collect();
    Box::leak(fields.into_boxed_slice())
}

fn load_catalog() -> Result<HashMap<String, Agent>, String> {
    let mut agents = HashMap::new();
    for &(directory, metadata, prompt) in BUILTIN_AGENTS {
        let definition: AgentDefinition =
            serde_yaml::from_str(metadata).map_err(|error| format!("{directory}: {error}"))?;
        if definition.id != directory
            || !valid_id(&definition.id)
            || !valid_id(&definition.model_task)
            || definition.version == 0
            || definition
                .required_input
                .iter()
                .chain(&definition.required_output)
                .any(|s| s.is_empty())
        {
            return Err(format!("invalid agent metadata: {directory}"));
        }
        let instructions = match definition.prompt_policy.as_deref() {
            Some(id) if prompt.trim().is_empty() => policy(id)?,
            Some(_) => return Err(format!("{directory}: choose prompt.md or prompt_policy")),
            None => trim_file_ending(prompt),
        };
        if instructions.trim().is_empty() {
            return Err(format!("empty agent prompt: {directory}"));
        }
        for id in definition
            .policies
            .iter()
            .chain(definition.wire_policy.iter())
        {
            policy(id)?;
        }
        let typed = match definition.response {
            ResponseKind::JsonSchema => {
                let id: PromptId = definition
                    .schema
                    .parse()
                    .map_err(|e: crate::workflow_foundation::ContractError| e.to_string())?;
                let operation_kind = definition.operation_kind.ok_or_else(|| {
                    format!("{directory}: operation_kind required for native schema")
                })?;
                // Only the original definition owns the persisted typed prompt
                // identity. Additional agents may reuse a native schema without
                // adding a Rust enum case or silently changing its provenance.
                if id.as_str() == directory {
                    Some(PromptDefinition {
                        id,
                        version: definition.version,
                        operation_kind,
                        required_input: static_fields(&definition.required_input),
                        required_output: static_fields(&definition.required_output),
                        instructions,
                    })
                } else {
                    None
                }
            }
            ResponseKind::JsonObject if definition.schema == "json_object" => None,
            ResponseKind::StreamText if definition.schema == "stream_text" => None,
            _ => return Err(format!("{directory}: response and schema differ")),
        };
        let id = definition.id.clone();
        if agents
            .insert(
                id.clone(),
                Agent {
                    definition,
                    instructions,
                    typed,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate agent: {id}"));
        }
    }
    Ok(agents)
}

fn catalog() -> &'static HashMap<String, Agent> {
    static CATALOG: OnceLock<HashMap<String, Agent>> = OnceLock::new();
    CATALOG.get_or_init(|| load_catalog().expect("invalid embedded agent catalog"))
}

fn agent(id: &str) -> Result<&'static Agent, String> {
    catalog()
        .get(id)
        .ok_or_else(|| format!("unknown agent: {id}"))
}

pub(crate) fn definition(id: &str) -> Result<&'static AgentDefinition, String> {
    Ok(&agent(id)?.definition)
}

pub(crate) fn instructions(id: &str) -> Result<&'static str, String> {
    Ok(agent(id)?.instructions)
}

pub(crate) fn prompt_definition(id: PromptId) -> &'static PromptDefinition {
    agent(id.as_str())
        .expect("missing typed agent definition")
        .typed
        .as_ref()
        .expect("missing native schema binding")
}

pub(crate) fn wire_policy(id: PromptId) -> Result<&'static str, String> {
    definition(id.as_str())?
        .wire_policy
        .as_deref()
        .map(policy)
        .transpose()
        .map(|p| p.unwrap_or(""))
}

pub(crate) struct AgentController {
    client: reqwest::Client,
    base_url: String,
    model: String,
    api_key: String,
    routes: Option<profiles::AgentRoutes>,
}

impl AgentController {
    pub(crate) fn from_settings(settings_path: &Path, model_task: &str) -> Result<Self, String> {
        let (base, model, key) =
            crate::native::settings::provider_credentials_for(settings_path, model_task)?;
        let client = crate::native::settings::provider_client(settings_path)?;
        Self::new(client, base, model, key).with_settings_routes(settings_path)
    }

    pub(crate) fn for_agent(settings_path: &Path, id: &str) -> Result<Self, String> {
        let routes = profiles::resolve(settings_path)?;
        let target = routes.agent(id)?;
        let model_task = &definition(target)?.model_task;
        let (base, model, key) =
            crate::native::settings::provider_credentials_for(settings_path, model_task)?;
        let client = crate::native::settings::provider_client(settings_path)?;
        let mut controller = Self::new(client, base, model, key);
        controller.routes = Some(routes);
        Ok(controller)
    }

    pub(crate) fn new(
        client: reqwest::Client,
        base_url: String,
        model: String,
        api_key: String,
    ) -> Self {
        Self {
            client,
            base_url,
            model,
            api_key,
            routes: None,
        }
    }

    pub(crate) fn with_settings_routes(mut self, settings_path: &Path) -> Result<Self, String> {
        self.routes = Some(profiles::resolve(settings_path)?);
        Ok(self)
    }

    pub(crate) fn route_slot<'a>(&'a self, id: &'a str) -> Result<&'a str, String> {
        self.routes
            .as_ref()
            .map_or(Ok(id), |routes| routes.agent(id))
    }

    pub(crate) fn model(&self) -> &str {
        &self.model
    }

    pub(crate) fn structured_body(
        &self,
        id: PromptId,
        context: &Value,
        content: Value,
    ) -> Result<Value, String> {
        let target = self.route_slot(id.as_str())?;
        let declared = definition(target)?;
        // Existing typed domain workers persist this exact PromptId/version.
        // Never send a different instruction while recording the old identity.
        if target != id.as_str()
            || declared.response != ResponseKind::JsonSchema
            || declared.schema != id.as_str()
        {
            return Err(format!("mismatched structured agent: {id}"));
        }
        crate::workflow_foundation::structured_output::request_body(
            id,
            context,
            &self.model,
            content,
        )
    }

    pub(crate) fn json_body(
        &self,
        id: &str,
        context: Value,
        extras: Value,
    ) -> Result<Value, String> {
        self.json_body_with_instruction_suffix(id, context, extras, "")
    }

    pub(crate) fn json_body_with_instruction_suffix(
        &self,
        id: &str,
        context: Value,
        extras: Value,
        suffix: &str,
    ) -> Result<Value, String> {
        let target = self.route_slot(id)?;
        self.json_body_for_target(target, context, extras, suffix)
    }

    fn json_body_for_target(
        &self,
        id: &str,
        context: Value,
        extras: Value,
        suffix: &str,
    ) -> Result<Value, String> {
        let declared = definition(id)?;
        if declared.response != ResponseKind::JsonObject {
            return Err(format!("not a JSON-object agent: {id}"));
        }
        if declared.required_input.iter().any(|key| key == "context") && context.is_null() {
            return Err(format!("{id} requires context"));
        }
        let context = match context {
            Value::String(s) => s,
            value => value.to_string(),
        };
        let prompt = format!("{}{suffix}", instructions(id)?);
        let mut request = json!({"model":self.model,"response_format":{"type":"json_object"},"messages":[{"role":"system","content":prompt},{"role":"user","content":context}]});
        if let Some(extras) = extras.as_object() {
            for (key, value) in extras {
                if key != "max_completion_tokens" || value.as_u64().is_none_or(|n| n == 0) {
                    return Err(format!("unsupported agent transport option: {key}"));
                }
                request[key] = value.clone();
            }
        } else if !extras.is_null() {
            return Err("agent transport options must be an object".into());
        }
        Ok(request)
    }

    pub(crate) fn stream_body(&self, id: &str, messages: Value) -> Result<Value, String> {
        let id = self.route_slot(id)?;
        if definition(id)?.response != ResponseKind::StreamText {
            return Err(format!("not a streaming agent: {id}"));
        }
        if messages.pointer("/0/role").and_then(Value::as_str) != Some("system")
            || messages.pointer("/0/content").and_then(Value::as_str) != Some(instructions(id)?)
        {
            return Err(format!(
                "{id}: assembled messages must begin with declared prompt"
            ));
        }
        Ok(json!({"model": self.model,"messages":messages,"stream":true}))
    }

    /// Generic declaration-driven invocation for ordinary JSON agents.
    /// New agent IDs may reuse an existing native schema or a JSON-object
    /// contract without adding a Rust PromptId variant. Domain writes continue
    /// to require their own typed validation, provenance and approval.
    pub(crate) async fn run_json(
        &self,
        id: &str,
        context: Value,
        token: Option<&CancellationToken>,
    ) -> Result<Value, String> {
        let id = self.route_slot(id)?;
        let definition = definition(id)?;
        let input = json!({"context": context});
        for field in &definition.required_input {
            if input.get(field).is_none_or(Value::is_null) {
                return Err(format!("{id} requires input field {field}"));
            }
        }
        let (body, native_contract) = match definition.response {
            ResponseKind::JsonSchema => {
                let schema: PromptId = definition
                    .schema
                    .parse()
                    .map_err(|e: crate::workflow_foundation::ContractError| e.to_string())?;
                let prompt = if schema.as_str() == id {
                    crate::workflow_foundation::build_prompt(schema, &input)
                        .map_err(|e| e.to_string())?
                        .content
                } else {
                    let mut prompt = instructions(id)?.to_owned();
                    for name in &definition.policies {
                        let fragment = policy(name)?;
                        if !fragment.starts_with('\n') {
                            prompt.push_str("\n\n");
                        }
                        prompt.push_str(fragment);
                    }
                    prompt.push_str(policy("context_boundary")?);
                    prompt.push_str(&match &input["context"] {
                        Value::String(value) => value.clone(),
                        value => value.to_string(),
                    });
                    prompt
                };
                (
                    crate::workflow_foundation::structured_output::request_body(
                        schema,
                        &input["context"],
                        &self.model,
                        json!(prompt),
                    )?,
                    Some(schema),
                )
            }
            ResponseKind::JsonObject => (
                self.json_body_for_target(id, input["context"].clone(), Value::Null, "")?,
                None,
            ),
            ResponseKind::StreamText => return Err(format!("not a JSON agent: {id}")),
        };
        let response = self.send(body, token).await?;
        if !response.status().is_success() {
            return Err(crate::workflow_foundation::structured_output::http_error(
                response.status(),
            ));
        }
        let payload: Value = if let Some(token) = token {
            tokio::select! {
                biased;
                _ = token.cancelled() => return Err("cancelled".into()),
                payload = response.json() => payload.map_err(|e| e.to_string())?,
            }
        } else {
            response.json().await.map_err(|e| e.to_string())?
        };
        let value = if let Some(schema) = native_contract {
            let value = crate::workflow_foundation::structured_output::parse_completion(
                schema,
                &input["context"],
                &payload,
            )?;
            crate::workflow_foundation::validate_prompt_output(schema, &value)
                .map_err(|e| e.to_string())?;
            value
        } else {
            let raw = payload
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .ok_or("agent response missing content")?;
            serde_json::from_str::<Value>(raw).map_err(|e| format!("invalid_agent_output: {e}"))?
        };
        if !value.is_object()
            || definition.required_output.iter().any(|field| {
                field
                    .split('.')
                    .try_fold(&value, |node, segment| node.get(segment))
                    .is_none_or(Value::is_null)
            })
        {
            return Err(format!("{id}: invalid or missing declared output"));
        }
        Ok(value)
    }

    /// The single completion transport; domain callers retain envelope-specific
    /// diagnostics, cancellation of body reads, typed validation and transactions.
    pub(crate) async fn send(
        &self,
        body: Value,
        token: Option<&CancellationToken>,
    ) -> Result<reqwest::Response, String> {
        let request = self
            .client
            .post(format!(
                "{}/chat/completions",
                self.base_url.trim_end_matches('/')
            ))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send();
        if let Some(token) = token {
            tokio::select! {
                biased;
                _ = token.cancelled() => Err("cancelled".into()),
                response = request => response.map_err(|e| e.to_string()),
            }
        } else {
            request.await.map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_typed_agents_remain_bound_and_generic_agents_need_no_prompt_id() {
        for id in crate::workflow_foundation::ALL_PROMPT_IDS {
            let declared = definition(id.as_str()).unwrap();
            let typed = prompt_definition(id);
            assert_eq!(typed.version, declared.version);
            assert_eq!(declared.schema, id.as_str());
            assert_eq!(typed.id, id);
            assert!(!typed.instructions.trim().is_empty());
        }
        assert!(definition("report_writer").is_ok());
        assert!("report_writer".parse::<PromptId>().is_err());
        assert!(instructions("missing_agent").is_err());
        assert!(BUILTIN_AGENTS.len() > crate::workflow_foundation::ALL_PROMPT_IDS.len());
    }

    #[tokio::test]
    async fn generic_json_agent_invokes_by_string_id_and_checks_declared_output() {
        use crate::workflow_foundation::structured_output::test_server;
        for candidate in [json!({"sections": []}), json!({"unrelated": true})] {
            let (base, server) = test_server::serve(candidate.clone(), 200).await;
            let controller =
                AgentController::new(reqwest::Client::new(), base, "fixture".into(), "key".into());
            let result = controller
                .run_json("report_writer", json!({"records": []}), None)
                .await;
            let sent = server.await.unwrap();
            assert_eq!(sent["response_format"]["type"], "json_object");
            assert_eq!(
                sent["messages"][0]["content"],
                instructions("report_writer").unwrap()
            );
            if candidate.get("sections").is_some() {
                assert_eq!(result.unwrap(), candidate);
            } else {
                assert!(result.unwrap_err().contains("missing declared output"));
            }
        }
    }

    #[test]
    fn declarations_are_embedded_and_request_options_cannot_replace_contract() {
        // Only the embedded data is consulted: no runtime read of cwd, bundle,
        // executable location, or the original source tree.
        let controller = AgentController::new(
            reqwest::Client::new(),
            "http://localhost".into(),
            "fixture".into(),
            "key".into(),
        );
        assert!(!instructions("report_writer").unwrap().is_empty());
        assert!(controller
            .json_body(
                "report_writer",
                json!({"fixture":"context"}),
                json!({"model":"unapproved"})
            )
            .is_err());
        let request = controller
            .json_body("report_writer", json!({"fixture":"context"}), json!({}))
            .unwrap();
        assert_eq!(request["model"], "fixture");
        assert_eq!(request["response_format"]["type"], "json_object");
        assert_eq!(
            request["messages"][0]["content"],
            instructions("report_writer").unwrap()
        );
        assert!(controller
            .json_body("report_writer", Value::Null, Value::Null)
            .is_err());
    }
}
