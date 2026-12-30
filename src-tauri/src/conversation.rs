use crate::{agents::AgentController, native, NativeApplication, NativeResponse};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::ipc::Channel;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Default)]
pub(crate) struct RequestRegistry {
    active: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum StreamEvent {
    Chunk { data: Vec<u8> },
    Complete,
    Cancelled,
    Error { message: String },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConversationInput {
    request_id: String,
    entity_type: String,
    entity_id: String,
    message: String,
    mode: String,
    locale: String,
    #[serde(default)]
    evidence_refs: Vec<String>,
}

impl RequestRegistry {
    async fn register(&self, request_id: &str) -> Result<CancellationToken, String> {
        if request_id.is_empty() || request_id.len() > 128 {
            return Err("Invalid request identifier".into());
        }
        let mut active = self.active.lock().await;
        if active.contains_key(request_id) {
            return Err("Request identifier is already active".into());
        }
        let token = CancellationToken::new();
        active.insert(request_id.to_owned(), token.clone());
        Ok(token)
    }

    async fn finish(&self, request_id: &str) {
        self.active.lock().await.remove(request_id);
    }

    async fn cancel(&self, request_id: &str) -> bool {
        if let Some(token) = self.active.lock().await.remove(request_id) {
            token.cancel();
            true
        } else {
            false
        }
    }
}

// Preserve exact newlines/quotes in the stream. The text-only SSE protocol
// flattened Markdown fences and lists before they reached the legacy chat.
fn markdown_delta(text: &str) -> Result<Vec<u8>, String> {
    let json = serde_json::to_string(text).map_err(|error| error.to_string())?;
    Ok(format!("event: markdown_delta\ndata: {json}\n\n").into_bytes())
}

#[tauri::command]
pub(crate) async fn conversation_stream(
    application: tauri::State<'_, NativeApplication>,
    registry: tauri::State<'_, RequestRegistry>,
    input: ConversationInput,
    on_event: Channel<StreamEvent>,
) -> Result<NativeResponse, String> {
    let ConversationInput {
        request_id,
        entity_type,
        entity_id,
        message,
        mode,
        locale,
        evidence_refs,
    } = input;
    if message.trim().is_empty() {
        return Err("message is required".into());
    }
    let request = native::conversation_context::build(
        &application.db_path(),
        &entity_type,
        &entity_id,
        &mode,
        &locale,
        &message,
        &evidence_refs,
    )?;
    let controller =
        AgentController::from_settings(&application.settings_path(), request.model_task)?;
    if controller.model().trim().is_empty() {
        return Err("Provider model is required".into());
    }
    let model = controller.model().to_owned();
    let body = controller.stream_body(request.model_task, request.messages)?;
    let token = registry.register(&request_id).await?;
    let source_revision = request.source_revision.clone();
    let context_scope = request.context_scope.clone();
    let retrieval_snapshot_hash = request.retrieval_snapshot_hash.clone();
    let registry = registry.inner().clone();
    let db_path = application.db_path();
    tauri::async_runtime::spawn(async move {
        let task = async {
            let response = match controller.send(body, Some(&token)).await {
                Ok(response) => response,
                Err(_) if token.is_cancelled() => {
                    let _ = on_event.send(StreamEvent::Cancelled);
                    return Ok(());
                }
                Err(error) => return Err(error),
            };
            if !response.status().is_success() {
                return Err(format!("Provider request failed ({})", response.status()));
            }
            let mut source = response.bytes_stream();
            let mut buffer = String::new();
            let mut output = String::new();
            loop {
                let chunk = tokio::select! {
                    _ = token.cancelled() => {
                        let _ = on_event.send(StreamEvent::Cancelled);
                        return Ok(());
                    }
                    chunk = source.next() => chunk,
                };
                let Some(chunk) = chunk else {
                    break;
                };
                let chunk = chunk.map_err(|error| error.to_string())?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(end) = buffer.find('\n') {
                    let line = buffer[..end].trim_end_matches('\r').to_owned();
                    buffer.drain(..=end);
                    let Some(data) = line.strip_prefix("data: ") else {
                        continue;
                    };
                    if data == "[DONE]" {
                        break;
                    }
                    let value: serde_json::Value =
                        serde_json::from_str(data).map_err(|error| error.to_string())?;
                    let Some(text) = value
                        .pointer("/choices/0/delta/content")
                        .and_then(serde_json::Value::as_str)
                    else {
                        continue;
                    };
                    let remaining = 1_200usize.saturating_sub(output.chars().count());
                    if remaining == 0 {
                        break;
                    }
                    let compact = text.chars().take(remaining).collect::<String>();
                    output.push_str(&compact);
                    let data = markdown_delta(&compact)?;
                    if on_event.send(StreamEvent::Chunk { data }).is_err() {
                        token.cancel();
                        return Ok(());
                    }
                }
                if token.is_cancelled() {
                    let _ = on_event.send(StreamEvent::Cancelled);
                    return Ok(());
                }
            }
            native::workflow::record_ai_run(
                &db_path,
                &entity_type,
                &entity_id,
                &message,
                &output,
                &model,
                &source_revision,
                &context_scope,
                &retrieval_snapshot_hash,
            )?;
            let _ = on_event.send(StreamEvent::Chunk {
                data: b"event: done\ndata: done\n\n".to_vec(),
            });
            let _ = on_event.send(StreamEvent::Complete);
            Ok::<(), String>(())
        }
        .await;
        if let Err(message) = task {
            let _ = on_event.send(StreamEvent::Error { message });
        }
        registry.finish(&request_id).await;
    });
    Ok(NativeResponse {
        status: 200,
        body: serde_json::Value::Null,
    })
}

#[tauri::command]
pub(crate) async fn cancel_conversation(
    registry: tauri::State<'_, RequestRegistry>,
    request_id: String,
) -> Result<bool, String> {
    Ok(registry.cancel(&request_id).await)
}

#[cfg(test)]
mod markdown_tests {
    #[test]
    fn markdown_stream_preserves_fenced_diagrams_and_sse_boundaries() {
        let source = "안녕\n\n```mermaid\nflowchart LR\nA-->B\n```\n\nevent: done";
        let bytes = super::markdown_delta(source).unwrap();
        let wire = String::from_utf8(bytes).unwrap();
        let lines: Vec<_> = wire.lines().collect();
        assert_eq!(lines[0], "event: markdown_delta");
        assert_eq!(
            serde_json::from_str::<String>(lines[1].strip_prefix("data: ").unwrap()).unwrap(),
            source
        );
        assert_eq!(lines.len(), 3);
    }
}
