use super::AgentController;
use crate::native::settings;
use crate::workflow_foundation::{build_prompt, validate_prompt_output, PromptId};
use serde_json::{json, Value};
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub(crate) async fn provider_json(
    settings_path: &Path,
    task_kind: &str,
    prompt_id: PromptId,
    context: Value,
    token: Option<&CancellationToken>,
) -> Result<Value, String> {
    provider_json_with_images(settings_path, task_kind, prompt_id, context, &[], token).await
}

pub(crate) fn provider_content(prompt: String, images: &[Value]) -> Value {
    if images.is_empty() {
        return json!(prompt);
    }
    let mut content = vec![json!({"type":"text","text":prompt})];
    content.extend_from_slice(images);
    json!(content)
}

pub(crate) async fn provider_json_with_images(
    settings_path: &Path,
    task_kind: &str,
    prompt_id: PromptId,
    context: Value,
    images: &[Value],
    token: Option<&CancellationToken>,
) -> Result<Value, String> {
    provider_json_with_images_tracked(
        settings_path,
        task_kind,
        prompt_id,
        context,
        images,
        token,
        None,
    )
    .await
}
pub(crate) async fn provider_json_with_images_tracked(
    settings_path: &Path,
    task_kind: &str,
    prompt_id: PromptId,
    context: Value,
    images: &[Value],
    token: Option<&CancellationToken>,
    tracking: Option<&crate::native::foreground_jobs::Tracking>,
) -> Result<Value, String> {
    provider_json_with_images_inner(
        settings_path,
        task_kind,
        prompt_id,
        context,
        images,
        token,
        tracking,
        false,
    )
    .await
    .map(|(result, _)| result)
}

/// Execute the same validated structured call, with content-free diagnostic metadata.
/// Provider usage fields are optional; never estimate token counts from text bytes.
pub(crate) async fn provider_json_with_images_measured(
    settings_path: &Path,
    task_kind: &str,
    prompt_id: PromptId,
    context: Value,
    images: &[Value],
    token: Option<&CancellationToken>,
) -> Result<(Value, Value), String> {
    provider_json_with_images_inner(
        settings_path,
        task_kind,
        prompt_id,
        context,
        images,
        token,
        None,
        true,
    )
    .await
}

fn request_metrics(model: &str, body: &Value) -> Value {
    // Measure the material actually sent, including appended wire-policy text
    // and text labels for images; never serialize the content into the metrics.
    let content = &body["messages"][0]["content"];
    let prompt_bytes = content.as_str().map_or(0, str::len);
    let (prompt_bytes, count, encoded_bytes) = content.as_array().into_iter().flatten().fold(
        (prompt_bytes, 0usize, 0usize),
        |(text_bytes, count, bytes), part| {
            match part["type"].as_str() {
                Some("text") => (
                    text_bytes.saturating_add(part["text"].as_str().map_or(0, str::len)),
                    count,
                    bytes,
                ),
                Some("image_url") => {
                    // Count encoded image data, not its data-URI prefix or URL.
                    let size = part["image_url"]["url"]
                        .as_str()
                        .and_then(|url| url.strip_prefix("data:"))
                        .and_then(|data| data.split_once(";base64,"))
                        .map(|(_, encoded)| encoded.len())
                        .unwrap_or(0);
                    (
                        text_bytes,
                        count.saturating_add(1),
                        bytes.saturating_add(size),
                    )
                }
                _ => (text_bytes, count, bytes),
            }
        },
    );
    json!({
        "model": model.chars().take(256).collect::<String>(),
        "promptBytes": prompt_bytes,
        "imageCount": count,
        "encodedImageBytes": encoded_bytes
    })
}

fn add_usage_metrics(metrics: &mut Value, payload: &Value) {
    for (provider_key, metric_key) in [
        ("prompt_tokens", "promptTokens"),
        ("completion_tokens", "completionTokens"),
    ] {
        // Only copy literal nonnegative integer counts supplied by the provider.
        if let Some(count) = payload["usage"][provider_key].as_u64() {
            metrics[metric_key] = json!(count);
        }
    }
}

async fn provider_json_with_images_inner(
    settings_path: &Path,
    task_kind: &str,
    prompt_id: PromptId,
    context: Value,
    images: &[Value],
    token: Option<&CancellationToken>,
    tracking: Option<&crate::native::foreground_jobs::Tracking>,
    measured: bool,
) -> Result<(Value, Value), String> {
    let controller = AgentController::from_settings(settings_path, task_kind)?;
    if let Some(tracking) = tracking {
        tracking.set_model(controller.model())?;
    }
    if controller.model().trim().is_empty() {
        return Err("Configure a model in AI setup before using AI".into());
    }
    let encoded = if prompt_id == PromptId::WorkPreviewInvestigation
        && controller.investigation_aliases_enabled()?
    {
        Some(
            crate::workflow_foundation::preview_references::InvestigationAliases::encode(&context)?,
        )
    } else {
        None
    };
    let wire_context = encoded.as_ref().map_or(&context, |(wire, _)| wire);
    let mut prompt = build_prompt(
        prompt_id,
        &settings::prompt_input(settings_path, prompt_id, wire_context.clone())?,
    )
    .map_err(|error| error.to_string())?
    .content;
    if encoded.is_some() {
        const ALIAS_WIRE: &str = "\nTransport encoding: references use request-local aliases such as R1. Copy only the exact supplied referenceId values into referenceIds; aliases are not source titles and belong only in that output field.";
        let boundary = prompt
            .find(super::CONTEXT_BOUNDARY)
            .ok_or("missing prompt context boundary")?;
        prompt.insert_str(boundary, ALIAS_WIRE);
    }
    let body =
        controller.structured_body(prompt_id, wire_context, provider_content(prompt, images))?;
    let mut metrics = if measured {
        request_metrics(controller.model(), &body)
    } else {
        Value::Null
    };
    if let Some(tracking) = tracking {
        tracking.call_started()?;
    }
    let response = controller.send(body, token).await?;
    if let Some(tracking) = tracking {
        tracking.call_completed()?;
    }
    if !response.status().is_success() {
        if let Some(error) = controller.configured_transport_rejection(prompt_id, response.status()) {
            return Err(error);
        }
        return Err(if images.is_empty() {
            crate::workflow_foundation::structured_output::http_error(response.status())
        } else {
            format!("image_input_rejected: attached images were sent, but the provider rejected the request ({}); check model image support and provider settings", response.status())
        });
    }
    let payload = response
        .json::<Value>()
        .await
        .map_err(|error| error.to_string())?;
    let mut result = crate::workflow_foundation::structured_output::parse_completion(
        prompt_id,
        wire_context,
        &payload,
    )?;
    if let Some((_, aliases)) = encoded {
        aliases.restore(&mut result)?;
        let schema = crate::workflow_foundation::structured_output::schema(prompt_id, &context)?;
        crate::workflow_foundation::structured_output::validate_shape(
            &schema, &schema, &result, "", false,
        )?;
    }
    if matches!(
        prompt_id,
        PromptId::WorkPreviewPlanner | PromptId::WorkPreviewFinalizer
    ) {
        crate::native::reference_aware_workbench::normalize_response(
            prompt_id,
            &mut result,
            &context,
        );
    } else {
        crate::workflow_foundation::normalize_prompt_output(prompt_id, &mut result);
    }
    validate_prompt_output(prompt_id, &result).map_err(|error| {
        if prompt_id == PromptId::WorkPreviewFinalizer {
            format!("preview_claim_validation: {error}")
        } else {
            error.to_string()
        }
    })?;
    if measured {
        add_usage_metrics(&mut metrics, &payload);
    }
    Ok((result, metrics))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Local HTTP fixture with a complete OpenAI-compatible envelope, including
    // documented usage when supplied. It records one request and never contacts
    // a real provider.
    async fn serve_envelope(payload: Value) -> (String, tokio::task::JoinHandle<Value>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            let (end, length) = loop {
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                bytes.extend_from_slice(&chunk[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let length = String::from_utf8_lossy(&bytes[..end])
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap();
                    if bytes.len() >= end + 4 + length {
                        break (end, length);
                    }
                }
            };
            let request: Value = serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            let payload = payload.to_string();
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).as_bytes()).await.unwrap();
            request
        });
        (base, task)
    }

    #[tokio::test]
    async fn measured_structured_call_returns_original_result_and_content_free_metrics() {
        for (with_images, usage) in [
            (
                true,
                Some(json!({
                    "prompt_tokens": 91,
                    "completion_tokens": 12,
                    "unrelated": "private-usage-value"
                })),
            ),
            (false, None),
            (
                false,
                Some(json!({"prompt_tokens": "not-a-count", "completion_tokens": -1})),
            ),
        ] {
            let result = json!({"message": "fixture-result"});
            let mut envelope = json!({"choices": [{
                "finish_reason": "stop",
                "message": {"content": result.to_string()}
            }]});
            if let Some(usage) = usage.clone() {
                envelope["usage"] = usage;
            }
            let (base, server) = serve_envelope(envelope).await;
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("settings.json");
            settings::save_provider(
                &path,
                &json!({"base_url":base,"model":"fixture-model","api_key":"fixture-private-key"}),
            )
            .unwrap();
            let context = json!({"description":"private-context"});
            let images = if with_images {
                vec![
                    json!({"type":"text","text":"private-image-label"}),
                    json!({"type":"image_url","image_url":{"url":"data:image/png;base64,AQID"}}),
                    json!({"type":"image_url","image_url":{"url":"data:image/jpeg;base64,AAECAw=="}}),
                ]
            } else {
                vec![]
            };
            let (actual, metrics) = provider_json_with_images_measured(
                &path,
                "completion_report",
                PromptId::RefinementResponse,
                context,
                &images,
                None,
            )
            .await
            .unwrap();
            assert_eq!(actual, result);
            let sent = server.await.unwrap();
            let content = &sent["messages"][0]["content"];
            let text_bytes = if with_images {
                content
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|part| part["text"].as_str())
                    .map(str::len)
                    .sum::<usize>()
            } else {
                content.as_str().unwrap().len()
            };
            let mut expected = json!({
                "model":"fixture-model",
                "promptBytes":text_bytes,
                "imageCount":if with_images {2} else {0},
                "encodedImageBytes":if with_images {12} else {0},
            });
            if with_images {
                expected["promptTokens"] = json!(91);
                expected["completionTokens"] = json!(12);
            }
            assert_eq!(metrics, expected);
            for secret in [
                "private-context",
                "private-image-label",
                "AQID",
                "AAECAw==",
                "fixture-private-key",
                "private-usage-value",
                "fixture-result",
            ] {
                assert!(!metrics.to_string().contains(secret));
            }
        }
    }
}
