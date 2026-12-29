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
    let controller = AgentController::from_settings(settings_path, task_kind)?;
    if let Some(tracking) = tracking {
        tracking.set_model(controller.model())?;
    }
    if controller.model().trim().is_empty() {
        return Err("Configure a model in AI setup before using AI".into());
    }
    let prompt = build_prompt(
        prompt_id,
        &settings::prompt_input(settings_path, prompt_id, context.clone())?,
    )
    .map_err(|error| error.to_string())?
    .content;
    let body = controller.structured_body(prompt_id, &context, provider_content(prompt, images))?;
    if let Some(tracking) = tracking {
        tracking.call_started()?;
    }
    let response = controller.send(body, token).await?;
    if let Some(tracking) = tracking {
        tracking.call_completed()?;
    }
    if !response.status().is_success() {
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
        prompt_id, &context, &payload,
    )?;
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
    Ok(result)
}
