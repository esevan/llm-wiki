mod compression;
mod compact_quotes;
mod evidence;

use super::{database, jobs, settings, NativeApplication, NativeResponse};
#[cfg(test)]
use crate::agents::workflow::Workflow;
use crate::agents::{self, AgentController};
use crate::domain::report::SourceKind;
use crate::domain::report::{self, Block, Candidate, ModelOutput, Request, Source};
use crate::ports::vault_repository::VaultRepository;
use evidence::{EvidenceCollector, WikiEvidenceCollector};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn vault_key(root: &Path) -> Result<String, String> {
    Ok(root
        .canonicalize()
        .map_err(|_| "vault_unavailable")?
        .to_string_lossy()
        .into_owned())
}

fn id(input: &Value) -> Result<String, String> {
    input["reportId"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|value| value.to_string())
        .ok_or_else(|| "invalid_input".into())
}

fn location(id: &str) -> String {
    format!("Reports/report-{id}.md")
}

fn date(value: &str) -> Option<chrono::NaiveDate> {
    if let Ok(timestamp) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(timestamp.with_timezone(&chrono::Local).date_naive());
    }
    if let Ok(timestamp) = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S") {
        return Some(
            timestamp
                .and_utc()
                .with_timezone(&chrono::Local)
                .date_naive(),
        );
    }
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

// Match Workbench's active refinement subject rules rather than the historical
// task_refinements row, which records an already applied refinement.
const ELIGIBLE_TASKS: &str = "
    WITH active_refinement_subjects AS (
        SELECT COALESCE(s.task_id, (
            SELECT json_extract(d.result_json,'$.id')
            FROM refinement_proposal_decisions d
            WHERE d.session_id=s.id AND d.decision!='reject'
              AND json_extract(d.result_json,'$.taskRevision') IS NOT NULL
              AND NOT EXISTS(SELECT 1 FROM task_subtasks h
                  WHERE h.child_task_id=json_extract(d.result_json,'$.id'))
            ORDER BY d.created_at DESC,d.rowid DESC LIMIT 1
        )) AS task_id
        FROM refinement_sessions s
        WHERE s.state!='completed'
          AND NOT EXISTS(SELECT 1 FROM deleted_entities d
              WHERE d.entity_type='captures' AND d.entity_id=s.capture_id)
    ), report_tasks AS (
        SELECT t.id,r.title,t.last_user_activity_at,r.revision,r.created_at,
               r.detail,r.outcome,r.scope,r.non_goals,r.validation_criteria,
               CASE WHEN t.state='task' THEN 'refining' ELSE t.state END AS report_state
        FROM tasks t JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision
        WHERE t.archived_at IS NULL
          AND NOT EXISTS(SELECT 1 FROM deleted_entities d
              WHERE d.entity_type='tasks' AND d.entity_id=t.id)
          AND (t.state IN ('in_progress','completed') OR (
               t.state='task' AND t.execution_backlog=0
               AND NOT EXISTS(SELECT 1 FROM task_refinements f WHERE f.task_id=t.id)
               AND EXISTS(SELECT 1 FROM active_refinement_subjects a WHERE a.task_id=t.id)
          ))
    )";

fn candidates(connection: &Connection, input: &Value) -> Result<Value, String> {
    let q = input["query"].as_str().unwrap_or("").trim().to_lowercase();
    if q.len() > 512 {
        return Err("invalid_input".into());
    }
    let limit = input["limit"].as_i64().unwrap_or(50).clamp(1, 100);
    let offset = input["offset"].as_i64().unwrap_or(0).clamp(0, 1_000_000);
    let state = input["state"].as_str().unwrap_or("");
    if !matches!(state, "" | "in_progress" | "refining" | "completed") {
        return Err("invalid_input".into());
    }
    let mut statement = connection
        .prepare(&format!(
            "{ELIGIBLE_TASKS}
        SELECT id,title,last_user_activity_at,report_state FROM report_tasks
        WHERE (?1='' OR instr(lower(title),?1)>0)
          AND (?2='' OR report_state=?2)
        ORDER BY julianday(last_user_activity_at) DESC,id LIMIT ?3 OFFSET ?4"
        ))
        .map_err(err)?;
    let rows = statement
        .query_map(params![q, state, limit + 1, offset], |row| {
            Ok(json!({
                "id":row.get::<_,String>(0)?,"title":row.get::<_,String>(1)?,
                "state":row.get::<_,String>(3)?,"activityAt":row.get::<_,String>(2)?
            }))
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(
        json!({"tasks":rows.iter().take(limit as usize).collect::<Vec<_>>(),"nextOffset":if rows.len()>limit as usize{Some(offset+limit)}else{None}}),
    )
}

fn generate(app: &NativeApplication, input: Value) -> Result<Value, String> {
    let request: Request = serde_json::from_value(input).map_err(|_| "invalid_input")?;
    request.validate()?;
    let key = vault_key(&app.vault)?;
    let id = request.operation_id.to_string();
    let request_json = serde_json::to_string(&request).map_err(err)?;
    let mut connection = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut connection)?;
    let previous: Option<(String, String)> = tx
        .query_row(
            "SELECT vault_key,request_json FROM desktop_reports WHERE id=?",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    if let Some((stored_key, stored_request)) = previous {
        if stored_key != key || stored_request != request_json {
            return Err("operation_conflict".into());
        }
        tx.commit().map_err(err)?;
        return status(&connection, &app.vault, &id);
    }
    let budget = settings::context_size_bytes(&app.settings_path)?;
    let sources = WikiEvidenceCollector.collect(&tx, &request, budget)?;
    tx.execute("INSERT INTO desktop_reports(id,vault_key,request_json,sources_json,audience) VALUES(?,?,?,?,?)",
        params![id,key,request_json,serde_json::to_string(&sources).map_err(err)?,request.audience]).map_err(err)?;
    tx.execute("INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,result_interface,prompt_version) VALUES(?1,?2,'report',?1,'queued','report_writer',1)",
        params![id,report::KIND]).map_err(err)?;
    tx.commit().map_err(err)?;
    jobs::start_stored(
        &app.db_path,
        &app.settings_path,
        &app.vault,
        &app.jobs,
        &app.semantic,
        &id,
    )?;
    status(&connection, &app.vault, &id)
}

#[derive(Clone, Copy)]
enum ResponseStage {
    Draft,
    Verification,
}
impl ResponseStage {
    fn invalid(self, reason: &'static str) -> String {
        let stage = match self {
            Self::Draft => "draft",
            Self::Verification => "verification",
        };
        format!("invalid_result:{stage}:{reason}")
    }
}

// Ordinary job errors are not safe to expose as diagnostics. Accept only the
// exact stage and enumerated reason tokens emitted by this Reports pipeline.
fn response_diagnostic(error: &str) -> Option<Value> {
    let (stage, reason) = error.strip_prefix("invalid_result:")?.split_once(':')?;
    match (stage, reason) {
        (
            "draft" | "verification",
            "response_envelope" | "missing_content" | "oversized_content" | "content_schema",
        )
        | ("draft", "section_contract")
        | ("verification", "unknown_claim_id") => Some(json!({"stage":stage,"reason":reason})),
        _ => None,
    }
}

async fn model_json<T: serde::de::DeserializeOwned>(
    settings_path: &Path,
    agent_id: &str,
    stage: ResponseStage,
    context: Value,
    token: &CancellationToken,
) -> Result<T, String> {
    if token.is_cancelled() {
        return Err("generation_cancelled".into());
    }
    let controller = AgentController::for_operation(settings_path, agent_id)
        .map_err(|_| "provider_configuration_required")?;
    let body = controller.json_body(agent_id, context, json!({}))?;
    let bytes = body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["content"].as_str())
        .map(str::len)
        .sum::<usize>();
    if bytes > settings::context_size_bytes(settings_path)? {
        return Err("context_limit".into());
    }
    let response = controller.send(body, Some(token)).await.map_err(|_| {
        if token.is_cancelled() {
            "generation_cancelled"
        } else {
            "generation_failed"
        }
    })?;
    if !response.status().is_success() {
        return Err("generation_failed".into());
    }
    let payload: Value = tokio::select! { biased;
        _=token.cancelled()=>return Err("generation_cancelled".into()),
        value=response.json()=>value.map_err(|_|stage.invalid("response_envelope"))?
    };
    let raw = payload["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| stage.invalid("missing_content"))?;
    if raw.len() >= 200_000 {
        return Err(stage.invalid("oversized_content"));
    }
    let value: Value = serde_json::from_str(raw).map_err(|_| stage.invalid("content_schema"))?;
    if agent_id != "report_writer" {
        agents::validate_operation_json_output(agent_id, &value)
            .map_err(|_| stage.invalid("content_schema"))?;
    }
    // Writer envelope + per-section recovery remain domain-owned, so one
    // malformed section cannot discard all independent valid task sections.
    serde_json::from_value(value).map_err(|_| stage.invalid("content_schema"))
}

// Optional workflow steps retain their operation contract even when their
// implementation is null. Native guards continue to consume the typed result.
async fn model_step_json<T: serde::de::DeserializeOwned>(
    settings_path: &Path,
    step: &agents::workflow::Step,
    operation: &str,
    stage: ResponseStage,
    context: Value,
    token: &CancellationToken,
) -> Result<T, String> {
    if token.is_cancelled() {
        return Err("generation_cancelled".into());
    }
    if let Some(output) = step.disabled_output(operation)? {
        return serde_json::from_value(output).map_err(|_| stage.invalid("content_schema"));
    }
    model_json(settings_path, operation, stage, context, token).await
}

#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Verification {
    confirmed_claim_ids: Vec<String>,
    #[serde(default)]
    confirmed_heading_block_ids: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DraftEnvelope {
    sections: Vec<Value>,
}

// Only sections unambiguously attributable to this request may continue.
// Quarantine all copies of ambiguous blocks and all occurrences of duplicate claim IDs.
fn screen_draft(
    draft: DraftEnvelope,
    request: &Request,
    sources: &[Source],
) -> (ModelOutput, Vec<report::ReviewNote>) {
    use std::collections::HashMap;
    let mut groups: HashMap<&str, Vec<&Value>> = HashMap::new();
    let mut unknown = false;
    for raw in &draft.sections {
        match raw.get("blockId").and_then(Value::as_str) {
            Some(id)
                if request
                    .blocks
                    .iter()
                    .any(|b| b.id() == id && !matches!(b, Block::Toc { .. })) =>
            {
                groups.entry(id).or_default().push(raw);
            }
            _ => unknown = true,
        }
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for raw in &draft.sections {
        if let Some(claims) = raw.get("claims").and_then(Value::as_array) {
            for id in claims
                .iter()
                .filter_map(|c| c.get("id").and_then(Value::as_str))
            {
                *counts.entry(id).or_default() += 1;
            }
        }
    }
    let mut sections = vec![];
    let mut notes = vec![];
    if unknown {
        notes.push(report::ReviewNote {
            block_id: String::new(),
            title: String::new(),
            code: "unknown_section_omitted".into(),
        });
    }
    for block in &request.blocks {
        let Some(rows) = groups.get(block.id()) else {
            continue;
        };
        let damaged;
        if let [raw] = rows.as_slice() {
            let mut value = (*raw).clone();
            // Only normalize a missing collection that this requested block cannot use.
            // An explicit null or wrong type must continue to fail strict decoding.
            if let Some(fields) = value.as_object_mut() {
                let unused = match block {
                    Block::Task { .. } => Some("claimIds"),
                    Block::Extra { .. } => Some("claims"),
                    Block::Toc { .. } => None,
                };
                if let Some(unused) = unused {
                    fields.entry(unused).or_insert_with(|| json!([]));
                }
            }
            if let Ok(mut section) = serde_json::from_value::<report::InputSection>(value) {
                let shape_ok = section.claim_ids.len() <= 16
                    && section.claims.len() <= 16
                    && match block {
                        Block::Task { .. } => section.claim_ids.is_empty(),
                        Block::Extra { .. } => section.claims.is_empty(),
                        Block::Toc { .. } => false,
                    };
                if shape_ok {
                    if matches!(block, Block::Extra { .. }) {
                        section.heading = None;
                    }
                    // The writer-grounded status is native-only provenance;
                    // never accept it as a raw provider assertion.
                    for claim in &mut section.claims {
                        if claim.status == "writer_grounded" {
                            claim.status = "omitted".into();
                        }
                    }
                    let before = section.claims.len();
                    section.claims.retain(|c| {
                        !c.id.is_empty()
                            && c.id.len() <= 80
                            && counts.get(c.id.as_str()) == Some(&1)
                    });
                    damaged = before != section.claims.len();
                    sections.push(section);
                } else {
                    damaged = true;
                }
            } else {
                damaged = true;
            }
        } else {
            damaged = true;
        }
        if damaged {
            let title = match block {
                Block::Task { task_id, .. } => sources
                    .iter()
                    .find(|s| s.task_id == *task_id)
                    .map(|s| s.title.as_str())
                    .unwrap_or_default(),
                Block::Extra { title, .. } | Block::Toc { title, .. } => title,
            };
            notes.push(report::ReviewNote {
                block_id: block.id().into(),
                title: title.into(),
                code: "invalid_section_omitted".into(),
            });
        }
    }
    (ModelOutput { sections }, notes)
}

fn missing_task_reason(sources: &[Source], proposed: usize) -> &'static str {
    let mut dated = sources
        .iter()
        .filter(|source| {
            !source.text.is_empty()
                && matches!(
                    source.kind,
                    SourceKind::WorkLog
                        | SourceKind::CompletionEvidence
                        | SourceKind::CompletionReport
                )
        })
        .peekable();
    if sources.iter().all(|source| source.text.is_empty()) {
        "no_collected_evidence"
    } else if proposed > 0 {
        "local_check_no_claims"
    } else if dated.peek().is_none() {
        "no_progress_evidence_type"
    } else if !dated.any(|source| source.in_period || source.historical_outcome) {
        "no_progress_evidence_period"
    } else {
        "draft_no_claims"
    }
}

fn omission(block_id: &str, title: &str, code: &str) -> report::ReviewNote {
    report::ReviewNote {
        block_id: block_id.into(),
        title: title.into(),
        code: code.into(),
    }
}

async fn execute_report_task(
    settings_path: &Path,
    request: &Request,
    sources: &[Source],
    token: &CancellationToken,
) -> Result<(ModelOutput, Vec<report::ReviewNote>), String> {
    execute_report_task_slot(settings_path,request,sources,token,"report_task").await
}

async fn execute_report_task_slot(
    settings_path: &Path,
    request: &Request,
    sources: &[Source],
    token: &CancellationToken,
    slot: &str,
) -> Result<(ModelOutput, Vec<report::ReviewNote>), String> {
    let generation_blocks = request
        .blocks
        .iter()
        .filter(|block| !matches!(block, report::Block::Toc { .. }))
        .collect::<Vec<_>>();
    let model_sources = sources
        .iter()
        .filter(|s| s.kind != SourceKind::TaskActivity)
        .collect::<Vec<_>>();
    let routes = crate::agents::profiles::resolve(settings_path)?;
    let workflow =
        routes.native_workflow(slot, &["screen_draft", "finalize_reviewed_claims", "finalize_writer_grounded"], &["eligible_claims"])?;
    let mut flags = HashMap::new();
    let mut drafted: Option<DraftEnvelope> = None;
    let mut screening: Option<Candidate> = None;
    let mut result: Option<(ModelOutput, Vec<report::ReviewNote>)> = None;
    let mut eligible: HashSet<String> = HashSet::new();
    // Agent execution and native application of its typed result are separate
    // workflow nodes. Default still selects independent semantic review.
    let mut review_result: Option<(Verification, HashSet<String>, bool)> = None;
    let mut finalization_done = false;
    for step in workflow.steps() {
        if !step.enabled(&flags)? {
            continue;
        }
        let handler = if step.native.is_some() {
            step.native_id()?
        } else {
            step.operation_id()?
        };
        match handler {
            "report_writer" => {
                if drafted.is_some() || result.is_some() {
                    return Err("invalid_report_workflow_order".into());
                }
                let draft: DraftEnvelope = model_json(
                    settings_path,
                    step.operation_id()?,
                    ResponseStage::Draft,
                    json!({
                        "locale":request.locale,"audience":request.audience,"tone":request.tone,
                        "startDate":request.start_date,"endDate":request.end_date,"blocks":generation_blocks,
                        "sources":model_sources
                    }),
                    token,
                )
                .await?;
                drafted = Some(draft);
            }
            "report_writer_compact" => {
                if drafted.is_some() || result.is_some() {
                    return Err("invalid_report_workflow_order".into());
                }
                let catalog=compact_quotes::Catalog::new(request,sources)?;
                let wire=catalog.wire();
                let compact:Value=model_json(settings_path,step.operation_id()?,ResponseStage::Draft,json!({
                    "locale":request.locale,"audience":request.audience,"tone":request.tone,
                    "startDate":request.start_date,"endDate":request.end_date,"blocks":generation_blocks,
                    "sources":model_sources,"quotationCatalog":wire["quotationCatalog"],"taskAddress":wire["taskAddress"]
                }),token).await?;
                let canonical=catalog.restore(request,sources,compact)?;
                drafted=Some(serde_json::from_value(canonical).map_err(err)?);
            }
            "screen_draft" => {
                if result.is_some() {
                    return Err("invalid_report_workflow_order".into());
                }
                let (mut output, mut notes) = screen_draft(
                    drafted.take().ok_or("report_workflow_missing_draft")?,
                    request,
                    sources,
                );
                // First validate identifiers / quote bindings locally, then independently
                // check semantic support. The verifier can only remove, never add, prose.
                let writer_grounded = workflow.steps().iter().any(|node|
                    node.native.as_deref() == Some("finalize_writer_grounded"));
                let screened = report::candidate_with_mode(
                    request,
                    sources,
                    serde_json::from_value(serde_json::to_value(&output).map_err(err)?)
                        .map_err(err)?,
                    writer_grounded,
                )
                .map_err(|_| ResponseStage::Draft.invalid("section_contract"))?;
                eligible = screened
                    .evidence
                    .iter()
                    .map(|e| e.claim_id.clone())
                    .collect::<HashSet<_>>();
                if eligible.is_empty() {
                    if let Some(block) = request.blocks.first() {
                        if !notes.iter().any(|note| note.block_id == block.id()) {
                            let proposed = output
                                .sections
                                .iter()
                                .flat_map(|section| &section.claims)
                                .filter(|claim| claim.status == "confirmed")
                                .count();
                            notes.push(omission(
                                block.id(),
                                sources
                                    .first()
                                    .map(|source| source.title.as_str())
                                    .unwrap_or_default(),
                                missing_task_reason(sources, proposed),
                            ));
                        }
                    }
                    for section in &mut output.sections {
                        section.heading = None;
                    }
                }
                flags.insert("eligible_claims".into(), !eligible.is_empty());
                screening = Some(screened);
                result = Some((output, notes));
            }
            "report_verifier" => {
                if review_result.is_some() || finalization_done || eligible.is_empty() {
                    return Err("invalid_report_workflow_order".into());
                }
                let screening = screening
                    .as_ref()
                    .ok_or("report_workflow_missing_screening")?;
                let (output, _) = result.as_ref().ok_or("report_workflow_missing_screening")?;
                let claims = output
                    .sections
                    .iter()
                    .flat_map(|s| s.claims.iter())
                    .filter(|claim| eligible.contains(claim.id.as_str()))
                    .collect::<Vec<_>>();
                let headings = output
                    .sections
                    .iter()
                    .filter(|section| screening.sections.iter().any(|s| s.id == section.block_id))
                    .filter_map(|section| {
                        let heading = section.heading.as_deref()?;
                        let report::Block::Task { task_id, .. } =
                            request.blocks.iter().find(|b| b.id() == section.block_id)?
                        else {
                            return None;
                        };
                        let source_title = &sources.iter().find(|s| s.task_id == *task_id)?.title;
                        report::acceptable_heading(heading, source_title, &request.locale)
                            .then_some((
                                section.block_id.as_str(),
                                task_id.as_str(),
                                source_title.as_str(),
                                heading,
                            ))
                    })
                    .collect::<Vec<_>>();
                let verified: Verification = model_step_json(settings_path,step,"report_verifier",ResponseStage::Verification,json!({
                    "startDate":request.start_date,"endDate":request.end_date,"claims":claims,"sources":model_sources,
                    "locale":request.locale,
                    "headings":headings.iter().map(|(id, task, source, heading)|
                        json!({"blockId":id,"taskId":task,"sourceTitle":source,"heading":heading})).collect::<Vec<_>>()
                }), token).await?;
                let heading_ids = headings.iter().map(|(id, ..)| (*id).to_owned()).collect::<HashSet<_>>();
                review_result = Some((verified, heading_ids, step.disabled_output("report_verifier")?.is_some()));
            }
            "finalize_writer_grounded" => {
                if finalization_done || eligible.is_empty() {
                    return Err("invalid_report_workflow_order".into());
                }
                let (output, _) = result.as_mut().ok_or("report_workflow_missing_screening")?;

                    // Model claims have only the writer's analysis. Native
                    // keeps structurally valid bindings and tags that provenance;
                    // no independent confirmation IDs exist or are manufactured.
                    let writer = routes.atomic_agent("report_writer")?;
                    if review_result.is_some() || !matches!(writer, "report_writer_grounded" | "report_writer_batch_grounded") {
                        return Err("invalid_writer_grounded_workflow".into());
                    }
                    for section in &mut output.sections {
                        // Batch headings are writer-proposed source title translations;
                        // candidate rendering still applies the same literal/script guard.
                        // No independent review is represented for this workflow.
                        if writer != "report_writer_batch_grounded" {
                            section.heading = None;
                        }
                        for claim in &mut section.claims {
                            claim.status = if eligible.contains(&claim.id) {
                                "writer_grounded"
                            } else {
                                "omitted"
                            }.into();
                        }
                    }
                    finalization_done = true;
            }
            "finalize_reviewed_claims" => {
                if finalization_done || eligible.is_empty() {
                    return Err("invalid_report_workflow_order".into());
                }
                let (output, notes) = result.as_mut().ok_or("report_workflow_missing_screening")?;
                let (verified, heading_ids, verifier_disabled) =
                    review_result.take().ok_or("report_workflow_missing_review_result")?;
                // A verifier can retain only a supplied and locally eligible heading, never
                // add one. Unknown IDs (including extra-section IDs) have no effect.
                let approved_headings = verified.confirmed_heading_block_ids.into_iter()
                    .filter(|id| heading_ids.contains(id))
                    .collect::<HashSet<_>>();
                let approved = verified
                    .confirmed_claim_ids
                    .into_iter()
                    .collect::<std::collections::HashSet<_>>();
                if approved.iter().any(|id| !eligible.contains(id.as_str())) {
                    return Err(ResponseStage::Verification.invalid("unknown_claim_id"));
                }
                if approved.is_empty() {
                    if let Some(block) = request.blocks.first() {
                        notes.retain(|note| note.block_id != block.id());
                        notes.push(omission(
                            block.id(),
                            sources
                                .first()
                                .map(|source| source.title.as_str())
                                .unwrap_or_default(),
                            if verifier_disabled {
                                "verifier_disabled"
                            } else {
                                "verifier_no_claims"
                            },
                        ));
                    }
                }
                for section in &mut output.sections {
                    if !approved_headings.contains(section.block_id.as_str()) {
                        section.heading = None;
                    }
                    for claim in &mut section.claims {
                        if !approved.contains(&claim.id) {
                            claim.status = "omitted".into();
                        }
                    }
                }
                finalization_done = true;
            }
            _ => return Err("unknown_report_workflow_step".into()),
        }
    }
    if !eligible.is_empty() && !finalization_done {
        return Err("report_workflow_missing_finalization".into());
    }
    result.ok_or_else(|| "report_workflow_missing_screening".into())
}

#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExtraSelection {
    claim_ids: Vec<String>,
}

#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Polish {
    transitions: Vec<Transition>,
}

#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Transition {
    block_id: String,
    style: TransitionStyle,
}

#[derive(serde::Deserialize, PartialEq, Eq, Hash)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
enum TransitionStyle {
    Overview,
    Details,
}

const TRANSITION_OVERVIEW_KO: &str = "먼저 아래 내용을 정리했습니다.";
const TRANSITION_DETAILS_KO: &str = "이어서 태스크별 내용을 살펴봅니다.";
const TRANSITION_OVERVIEW_EN: &str = "The report opens with the following points.";
const TRANSITION_DETAILS_EN: &str = "Next, the task-level details.";

fn apply_transitions(request: &Request, candidate: &mut Candidate, polish: Polish) -> bool {
    use std::collections::HashSet;
    let mut ids = HashSet::new();
    let mut styles = HashSet::new();
    let first = candidate
        .sections
        .iter()
        .find(|section| !section.toc)
        .map(|section| section.id.as_str());
    if polish.transitions.len() > 2
        || polish.transitions.iter().any(|item| {
            !ids.insert(item.block_id.as_str())
                || !styles.insert(&item.style)
                || !candidate
                    .sections
                    .iter()
                    .any(|section| !section.toc && section.id == item.block_id)
                || match item.style {
                    TransitionStyle::Overview => first != Some(item.block_id.as_str()),
                    TransitionStyle::Details => first == Some(item.block_id.as_str())
                        || !request.blocks.iter().any(
                            |block| matches!(block, Block::Task { id, .. } if id == &item.block_id),
                        ),
                }
        })
    {
        return false;
    }
    for item in polish.transitions {
        let phrase = match (request.locale.as_str(), item.style) {
            ("ko", TransitionStyle::Overview) => TRANSITION_OVERVIEW_KO,
            ("ko", TransitionStyle::Details) => TRANSITION_DETAILS_KO,
            (_, TransitionStyle::Overview) => TRANSITION_OVERVIEW_EN,
            (_, TransitionStyle::Details) => TRANSITION_DETAILS_EN,
        };
        if let Some(section) = candidate
            .sections
            .iter_mut()
            .find(|section| section.id == item.block_id)
        {
            section.body = format!("{phrase}\n\n{}", section.body);
        }
    }
    true
}

/// The batch response must have every requested structural block and usable
/// source-bound evidence. No new native semantic assessment is introduced.
fn batch_result_usable(request: &Request, sources: &[Source], output: &ModelOutput, notes: &[report::ReviewNote]) -> bool {
    let expected = request.blocks.iter().filter(|block| !matches!(block, Block::Toc { .. }))
        .map(Block::id).collect::<HashSet<_>>();
    let actual = output.sections.iter().map(|section| section.block_id.as_str()).collect::<HashSet<_>>();
    if actual != expected || notes.iter().any(|note| matches!(note.code.as_str(), "invalid_section_omitted" | "unknown_section_omitted")) {
        return false;
    }
    let Ok(cloned) = serde_json::to_value(output).and_then(serde_json::from_value) else { return false; };
    report::candidate_with_mode(request, sources, cloned, true).is_ok_and(|candidate| !candidate.evidence.is_empty())
}

struct ReportRun<'a> {
    db: &'a Path,
    settings: &'a Path,
    token: &'a CancellationToken,
    worker: &'a str,
    id: &'a str,
}

impl ReportRun<'_> {
    fn phase(&self, phase: &str, completed: usize, total: usize) -> Result<(), String> {
        if self.token.is_cancelled() {
            return Err("generation_cancelled".into());
        }
        let changed = database::open(self.db)?.execute(
            "UPDATE ai_jobs_v2 SET input_json=json_set(input_json,'$.reportPhase',?1),progress_completed=?2,progress_total=?3
             WHERE id=?4 AND status='running' AND worker_id=?5",
            params![phase, completed, total, self.id, self.worker],
        ).map_err(err)?;
        if changed == 0 {
            return Err("generation_cancelled".into());
        }
        Ok(())
    }

    async fn draft(&self, request: &Request, sources: &mut [Source]) -> Result<Candidate, String> {
        let total = request
            .blocks
            .iter()
            .filter(|block| !matches!(block, Block::Toc { .. }))
            .count()
            + 1;
        let mut completed = 0;
        let mut output = ModelOutput {
            sections: Vec::new(),
        };
        let mut notes = Vec::new();
        let mut first_failure = None;
        let mut verified = Vec::new();
        let routes = crate::agents::profiles::resolve(self.settings)?;
        let writer_grounded = matches!(routes.workflow("report_task")?,
            "report_task_grounded_workflow" | "report_task_batch_grounded_workflow" | "report_task_compact_workflow");
        let workflow = routes.native_workflow(
            "report_generation",
            &["batch_task_workflow", "task_workflows", "screen_approved", "assemble_candidate"],
            &["compression_needed", "candidate_evidence", "batch_fallback_required"],
        )?;
        let mut flags = HashMap::from([
            ("compression_needed".into(), sources.iter().any(|source| source.compression_budget.is_some())),
            ("batch_fallback_required".into(), false),
        ]);
        let mut tasks_done = false;
        let mut screen_done = false;
        let mut extras_done = false;
        let mut compression_notes = Vec::new();
        let mut result: Option<Candidate> = None;
        for step in workflow.steps() {
            if !step.enabled(&flags)? {
                continue;
            }
            match step.id.as_str() {
                "compress" => {
                    if tasks_done {
                        return Err("invalid_report_workflow_order".into());
                    }
                    self.phase("compression", 0, request.blocks.len() + 1)?;
                    compression_notes = compression::prepare(
                        self.settings,
                        request,
                        sources,
                        self.token,
                        step.operation_id()?,
                    )
                    .await?;
                }
                "batch" => {
                    if step.native_id()? != "batch_task_workflow" || tasks_done || extras_done
                        || sources.iter().any(|source| source.compression_budget.is_some())
                        || !matches!(routes.workflow("report_task")?,"report_task_batch_grounded_workflow" | "report_task_compact_workflow")
                    {
                        return Err("invalid_report_workflow_order".into());
                    }
                    self.phase("tasks", 0, total)?;
                    let attempt = execute_report_task(self.settings, request, sources, self.token).await;
                    match attempt {
                        Ok((part, warnings)) if batch_result_usable(request, sources, &part, &warnings) => {
                            // Global IDs already passed the existing duplicate/quote/scope
                            // screen and must stay unchanged for the extra block references.
                            output = part;
                            notes.extend(warnings);
                            notes.push(omission("", "", "batch_report"));
                            if routes.workflow("report_task")? == "report_task_compact_workflow" {
                                notes.push(omission("", "", "compact_quote_report"));
                            }
                            completed = total.saturating_sub(1);
                            tasks_done = true;
                            extras_done = true;
                        }
                        Err(error) if self.token.is_cancelled() || error == "generation_cancelled" => return Err(error),
                        _ => {
                            // Exactly one declared fallback traversal. It uses the same
                            // scoped writer and normal additional-section selection.
                            flags.insert("batch_fallback_required".into(), true);
                            notes.push(omission("", "", "batch_report_fallback"));
                        }
                    }
                }
                "tasks" => {
                    if step.native_id()? != "task_workflows"
                        || tasks_done
                        || sources
                            .iter()
                            .any(|source| source.compression_budget.is_some())
                    {
                        return Err("invalid_report_workflow_order".into());
                    }
                    for block in &request.blocks {
                        let Block::Task { id, task_id, .. } = block else {
                            continue;
                        };
                        self.phase("tasks", completed, total)?;
                        completed += 1;
                        let selected = sources
                            .iter()
                            .filter(|source| source.task_id == *task_id)
                            .cloned()
                            .collect::<Vec<_>>();
                        if selected.iter().all(|source| source.text.is_empty()) {
                            notes.push(omission(
                                id,
                                selected
                                    .first()
                                    .map(|source| source.title.as_str())
                                    .unwrap_or_default(),
                                "no_collected_evidence",
                            ));
                            continue;
                        }
                        let scoped = Request {
                            blocks: vec![block.clone()],
                            ..request.clone()
                        };
                        let slot=if routes.workflow("report_task")?=="report_task_compact_workflow" {
                            "report_task_fallback"
                        } else { "report_task" };
                        match execute_report_task_slot(self.settings, &scoped, &selected, self.token,slot)
                            .await
                        {
                            Ok((part, warnings)) => {
                                notes.extend(warnings);
                                for mut section in part.sections {
                                    // Worker-owned IDs remain unique even when different model calls reuse an ID.
                                    for (position, claim) in section.claims.iter_mut().enumerate() {
                                        claim.id = format!("t{completed}-c{position}");
                                    }
                                    output.sections.push(section);
                                }
                            }
                            Err(error)
                                if self.token.is_cancelled() || error == "generation_cancelled" =>
                            {
                                return Err(error)
                            }
                            Err(error) => {
                                let code = if error.starts_with("invalid_result:verification:") {
                                    "task_verification_failed"
                                } else {
                                    "task_draft_failed"
                                };
                                first_failure.get_or_insert(error);
                                notes.push(report::ReviewNote {
                                    block_id: id.clone(),
                                    title: selected
                                        .first()
                                        .map(|source| source.title.clone())
                                        .unwrap_or_default(),
                                    code: code.into(),
                                });
                            }
                        }
                    }
                    tasks_done = true;
                }
                "screen" => {
                    if step.native_id()? != "screen_approved" || !tasks_done || screen_done {
                        return Err("invalid_report_workflow_order".into());
                    }
                    // Reuse local candidate screening before exposing any text to later calls.
                    let clone_output = |output: &ModelOutput| {
                        serde_json::from_value::<ModelOutput>(
                            serde_json::to_value(output).map_err(err)?,
                        )
                        .map_err(err)
                    };
                    let approved = report::candidate_with_mode(request, sources, clone_output(&output)?, writer_grounded)?;
                    if approved.evidence.is_empty() {
                        if let Some(error) = first_failure
                            .take()
                            .filter(|_| approved.sections.is_empty())
                        {
                            return Err(error);
                        }
                    } else {
                        for entry in &approved.evidence {
                            if let (Some(line), Some(source)) = (
                                entry.rendered_line.as_deref(),
                                sources.iter().find(|source| source.id == entry.source_id),
                            ) {
                                verified.push((
                                    entry.claim_id.clone(),
                                    line.to_owned(),
                                    source.task_id.clone(),
                                ));
                            }
                        }
                    }
                    screen_done = true;
                }
                "extras" => {
                    if !screen_done || extras_done || result.is_some() {
                        return Err("invalid_report_workflow_order".into());
                    }
                    for block in &request.blocks {
                        let Block::Extra {
                            id,
                            title,
                            instruction,
                            task_ids,
                        } = block
                        else {
                            continue;
                        };
                        self.phase("extras", completed, total)?;
                        completed += 1;
                        let allowed = verified
                            .iter()
                            .filter(|(_, _, task)| {
                                task_ids
                                    .as_ref()
                                    .is_none_or(|scope| scope.iter().any(|id| id == task))
                            })
                            .collect::<Vec<_>>();
                        if allowed.is_empty() {
                            notes.push(omission(id, title, "extra_no_scoped_claims"));
                            continue;
                        }
                        let response: Result<ExtraSelection, _> = model_step_json(self.settings, step, "report_extra_selector", ResponseStage::Draft, json!({
                            "locale":request.locale,"audience":request.audience,"tone":request.tone,
                            "blockId":id,"title":title,"instruction":instruction,
                            "approvedClaims":allowed.iter().map(|(id,line,_)| json!({"id":id,"line":line})).collect::<Vec<_>>()
                        }), self.token).await;
                        let mut seen = std::collections::HashSet::new();
                        match response {
                            Ok(selection) if selection.claim_ids.len() <= 16 => {
                                let submitted = selection.claim_ids.len();
                                let claim_ids = selection
                                    .claim_ids
                                    .into_iter()
                                    .filter(|id| {
                                        allowed.iter().any(|(approved, _, _)| approved == id)
                                            && seen.insert(id.clone())
                                    })
                                    .collect::<Vec<_>>();
                                if claim_ids.is_empty() || claim_ids.len() != submitted {
                                    notes.push(report::ReviewNote {
                                        block_id: id.clone(),
                                        title: title.clone(),
                                        code: if claim_ids.is_empty() {
                                            if step
                                                .disabled_output("report_extra_selector")?
                                                .is_some()
                                            {
                                                "extra_selector_disabled"
                                            } else {
                                                "extra_no_selected_claims"
                                            }
                                        } else {
                                            "unsupported_content_omitted"
                                        }
                                        .into(),
                                    });
                                }
                                output.sections.push(report::InputSection {
                                    block_id: id.clone(),
                                    heading: None,
                                    claims: vec![],
                                    claim_ids,
                                });
                            }
                            Err(error)
                                if self.token.is_cancelled() || error == "generation_cancelled" =>
                            {
                                return Err(error)
                            }
                            _ => notes.push(report::ReviewNote {
                                block_id: id.clone(),
                                title: title.clone(),
                                code: "extra_draft_failed".into(),
                            }),
                        }
                    }
                    extras_done = true;
                }
                "assemble" => {
                    if step.native_id()? != "assemble_candidate"
                        || !screen_done
                        || !extras_done
                        || result.is_some()
                    {
                        return Err("invalid_report_workflow_order".into());
                    }
                    let mut candidate = report::candidate_with_mode(
                        request,
                        sources,
                        std::mem::replace(
                            &mut output,
                            ModelOutput {
                                sections: Vec::new(),
                            },
                        ),
                        writer_grounded,
                    )?;
                    for note in notes.drain(..) {
                        candidate
                            .review_notes
                            .retain(|existing| existing.block_id != note.block_id);
                        candidate.review_notes.push(note);
                    }
                    flags.insert("candidate_evidence".into(), !candidate.evidence.is_empty());
                    result = Some(candidate);
                }
                "polish" => {
                    let candidate = result.as_mut().ok_or("report_workflow_missing_candidate")?;
                    if candidate.evidence.is_empty() {
                        return Err("invalid_report_workflow_order".into());
                    }
                    self.phase("polish", completed, total)?;
                    let polish: Result<Polish, _> = model_step_json(self.settings, step, "report_polish", ResponseStage::Draft,json!({
                        "locale":request.locale,"audience":request.audience,"tone":request.tone,
                        "sections":candidate.sections.iter().filter(|section| !section.toc).collect::<Vec<_>>(),
                    }), self.token).await;
                    match polish {
                        Err(error)
                            if self.token.is_cancelled() || error == "generation_cancelled" =>
                        {
                            return Err(error)
                        }
                        result => {
                            let applied = result
                                .is_ok_and(|polish| apply_transitions(request, candidate, polish));
                            let disabled = step.disabled_output("report_polish")?.is_some();
                            if disabled || !applied {
                                candidate.review_notes.push(report::ReviewNote {
                                    block_id: String::new(),
                                    title: String::new(),
                                    code: if disabled {
                                        "polish_disabled"
                                    } else {
                                        "polish_skipped"
                                    }
                                    .into(),
                                });
                            }
                        }
                    }
                }
                _ => return Err("unknown_report_workflow_step".into()),
            }
        }
        let mut candidate = result.ok_or("report_workflow_missing_candidate")?;
        candidate.review_notes.extend(compression_notes);
        if writer_grounded && !candidate.evidence.is_empty() {
            candidate.review_notes.push(report::ReviewNote {
                block_id: String::new(), title: String::new(),
                code: "writer_grounded_report".into(),
            });
        }
        Ok(candidate)
    }
}

pub(super) async fn run_job(
    db: &Path,
    settings: &Path,
    root: &Path,
    semantic: &super::semantic::SemanticEngine,
    token: &CancellationToken,
    worker: &str,
    id: &str,
) -> Result<(), String> {
    let (key,request_raw,sources_raw,candidate_raw) = database::open(db)?.query_row(
        "SELECT vault_key,request_json,sources_json,candidate_json FROM desktop_reports WHERE id=?",
        [id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?))).map_err(err)?;
    if key != vault_key(root)? {
        return Err("vault_unavailable".into());
    }
    if candidate_raw.is_none() {
        let request: Request = serde_json::from_str(&request_raw).map_err(err)?;
        let sources: Vec<Source> = serde_json::from_str(&sources_raw).map_err(err)?;
        let run = ReportRun {
            db,
            settings,
            token,
            worker,
            id,
        };
        let mut sources = sources;
        let candidate = run.draft(&request, &mut sources).await?;
        if token.is_cancelled() {
            return Ok(());
        }
        let mut connection = database::open(db)?;
        let tx = database::immediate_transaction(&mut connection)?;
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM ai_jobs_v2 WHERE id=? AND status='running' AND worker_id=?)",params![id,worker],|r|r.get::<_,bool>(0)).map_err(err)? { return Ok(()); }
        let stage = if candidate.sections.is_empty() {
            "no_reportable_content"
        } else {
            "save_pending"
        };
        let markdown = if candidate.sections.is_empty() {
            None
        } else {
            Some(report::render(
                &request,
                id,
                &candidate.title,
                &candidate.sections,
            ))
        };
        tx.execute("UPDATE desktop_reports SET title=?,stage=?,sources_json='[]',candidate_json=?,markdown=? WHERE id=?",
            params![candidate.title,stage,serde_json::to_string(&candidate).map_err(err)?,markdown,id]).map_err(err)?;
        if markdown.is_none() {
            tx.execute("UPDATE ai_jobs_v2 SET status='completed',progress_completed=progress_total,execution_outcome='succeeded',
                application_disposition='not_applicable',finished_at=CURRENT_TIMESTAMP WHERE id=?",[id]).map_err(err)?;
            tx.commit().map_err(err)?;
            return Ok(());
        }
        tx.commit().map_err(err)?;
    }
    if !token.is_cancelled() {
        save(db, root, semantic, id, Some(worker))?;
    }
    Ok(())
}

fn ensure_directory(root: &Path) -> Result<PathBuf, String> {
    let root = root.canonicalize().map_err(|_| "vault_unavailable")?;
    let dir = root.join("Reports");
    match std::fs::create_dir(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("save_failed".into()),
    }
    let meta = std::fs::symlink_metadata(&dir).map_err(|_| "save_failed")?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("external_conflict".into());
    }
    Ok(root)
}

fn saved_path(root: &Path, id: &str, title: &str, markdown: &str) -> Result<String, String> {
    let legacy = location(id);
    // Recover a pre-upgrade write or surface a conflict at its original path.
    if root.join(&legacy).symlink_metadata().is_ok() {
        return Ok(legacy);
    }
    let dir = root.join("Reports/Drafts");
    match std::fs::create_dir(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("save_failed".into()),
    }
    if !dir
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink())
    {
        return Err("external_conflict".into());
    }
    let fallback = if markdown.lines().any(|line| line == "locale: ko") {
        "보고서"
    } else {
        "Report"
    };
    let stem = super::document_filename::stem(title, fallback);
    let dated =
        super::document_filename::dated_stem(title, fallback, chrono::Local::now().date_naive());
    let relative = |name: &std::ffi::OsStr| -> Result<String, String> {
        Ok(format!(
            "Reports/Drafts/{}",
            name.to_str().ok_or("save_failed")?
        ))
    };
    // A process may have installed the Markdown before the save journal committed.
    // Recover only the exact ID-bearing body, even if a lower suffix is now free.
    for entry in std::fs::read_dir(&dir).map_err(|_| "save_failed")? {
        let entry = entry.map_err(|_| "save_failed")?;
        let name = entry.file_name();
        let Some(base) = name.to_str().and_then(|s| s.strip_suffix(".md")) else {
            continue;
        };
        if !super::document_filename::has_title(base, &stem) {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_file())
            && entry
                .metadata()
                .is_ok_and(|meta| meta.len() == markdown.len() as u64)
            && super::vault_navigation::bounded_read(&entry.path(), markdown.len() as u64)
                .is_ok_and(|bytes| bytes == markdown.as_bytes())
        {
            return relative(&name);
        }
    }
    let target = super::document_filename::available(&dir, &dated).map_err(|_| "save_failed")?;
    relative(target.file_name().ok_or("save_failed")?)
}

fn save(
    db: &Path,
    root: &Path,
    semantic: &super::semantic::SemanticEngine,
    id: &str,
    worker: Option<&str>,
) -> Result<(), String> {
    let key = vault_key(root)?;
    let mut connection = database::open(db)?;
    let tx = database::immediate_transaction(&mut connection)?;
    let (stage,md,job_status,owner,title):(String,Option<String>,String,String,String)=tx.query_row(
        "SELECT r.stage,r.markdown,j.status,j.worker_id,r.title FROM desktop_reports r JOIN ai_jobs_v2 j ON j.id=r.id WHERE r.id=? AND r.vault_key=?",
        params![id,key],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))
    ).optional().map_err(err)?.ok_or("report_not_found")?;
    if stage == "saved" {
        return Ok(());
    }
    if job_status == "cancelled"
        || worker.is_some_and(|w| w != owner || job_status != "running")
        || (worker.is_none() && matches!(job_status.as_str(), "running" | "queued"))
    {
        return Err("save_not_ready".into());
    }
    let md = md.ok_or("save_not_ready")?;
    let result = ensure_directory(root).and_then(|resolved| {
        let path = saved_path(&resolved, id, &title, &md)?;
        let adapter =
            crate::adapters::vault::MarkdownVaultAdapter::new(db, &resolved, semantic.clone());
        adapter
            .publish(&path, None, &md)
            .map(|hash| (hash, path))
            .map_err(|e| {
                if e.code == "publish_conflict" {
                    "external_conflict".into()
                } else {
                    "save_failed".into()
                }
            })
    });
    match result {
        Ok((hash, path)) => {
            tx.execute(
                "UPDATE desktop_reports SET stage='saved',file_hash=?,relative_path=? WHERE id=?",
                params![hash, path, id],
            )
            .map_err(err)?;
            tx.execute("UPDATE ai_jobs_v2 SET status='completed',progress_completed=progress_total,execution_outcome='succeeded',
                application_disposition='applied',error_code='',error_message='',finished_at=CURRENT_TIMESTAMP WHERE id=?",[id]).map_err(err)?;
        }
        Err(code) => {
            tx.execute(
                "UPDATE desktop_reports SET stage=? WHERE id=?",
                params![code, id],
            )
            .map_err(err)?;
            tx.execute("UPDATE ai_jobs_v2 SET status='failed',execution_outcome='succeeded',
                application_disposition='pending',error_code=?1,error_message=?1,finished_at=CURRENT_TIMESTAMP WHERE id=?2",params![code,id]).map_err(err)?;
        }
    }
    tx.commit().map_err(err)
}

type StatusRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);

fn status(connection: &Connection, root: &Path, id: &str) -> Result<Value, String> {
    let key = vault_key(root)?;
    let (stage,title,audience,request,candidate,file_hash,markdown,job_status,created,job_error,phase,relative_path): StatusRow = connection.query_row(
        "SELECT r.stage,r.title,r.audience,r.request_json,r.candidate_json,r.file_hash,r.markdown,j.status,r.created_at,j.error_message,json_extract(j.input_json,'$.reportPhase'),r.relative_path
         FROM desktop_reports r JOIN ai_jobs_v2 j ON j.id=r.id WHERE r.id=? AND r.vault_key=?",
        params![id,key],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?,r.get(9)?,r.get(10)?,r.get(11)?))
    ).optional().map_err(err)?.ok_or("report_not_found")?;
    let candidate: Option<Candidate> = candidate
        .map(|raw| serde_json::from_str(&raw).map_err(err))
        .transpose()?;
    let path = relative_path.unwrap_or_else(|| location(id));
    let mut exact = false;
    if stage == "saved"
        && path
            .strip_prefix("Reports/Drafts/")
            .or_else(|| path.strip_prefix("Reports/"))
            .is_some_and(|name| !name.contains(['/', '\\']) && name.ends_with(".md"))
    {
        let resolved = root.canonicalize().map_err(|_| "vault_unavailable")?;
        let dir = resolved.join("Reports");
        let file = resolved.join(&path);
        let regular_parent = file
            .parent()
            .is_some_and(|parent| parent.canonicalize().is_ok_and(|actual| actual == parent));
        if regular_parent
            && std::fs::symlink_metadata(&dir)
                .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
            && std::fs::symlink_metadata(&file)
                .is_ok_and(|m| m.is_file() && !m.file_type().is_symlink() && m.len() <= 500_000)
        {
            exact = std::fs::read_to_string(&file).ok().as_deref() == markdown.as_deref();
        }
    }
    // A copy is derived from the last app-owned snapshot, not from whatever the
    // external writer left at its path. Never expose this as the current file hash.
    let copy_base_hash = if stage == "saved" && !exact && candidate.is_some() {
        file_hash.as_deref().filter(|hash| {
            markdown
                .as_deref()
                .is_some_and(|body| digest(body.as_bytes()) == *hash)
        })
    } else {
        None
    };
    let stage = match (stage.as_str(), job_status.as_str()) {
        ("saved", _) if !exact => "external_conflict",
        ("save_pending", "failed") => "save_failed",
        ("save_pending", "cancelled") => "cancelled",
        ("queued", "running") => "generating",
        ("queued", "failed") => "generation_failed",
        ("queued", "cancelled") => "cancelled",
        (x, _) => x,
    };
    Ok(
        json!({"reportId":id,"stage":stage,"title":title,"audience":audience,"createdAt":created,
        "relativePath":if exact{Some(path)}else{None},"fileHash":if exact{file_hash.as_deref()}else{None},
        "copyBaseHash":copy_base_hash,
        "request":serde_json::from_str::<Value>(&request).map_err(err)?,
        "sections":candidate.as_ref().map(|c|&c.sections),"reviewNotes":candidate.as_ref().map(|c|&c.review_notes),
        "evidence":candidate.as_ref().map(|c|&c.evidence),"markdown":if exact{markdown}else{None},
        "failureDiagnostic":if stage=="generation_failed"{response_diagnostic(&job_error)}else{None},
        "generationPhase":phase.filter(|p| job_status=="running" && stage=="generating" && matches!(p.as_str(),"compression"|"tasks"|"extras"|"polish")),
        "canRetrySave":matches!(stage,"save_failed"|"external_conflict")&&job_status=="failed"}),
    )
}

fn list(connection: &Connection, root: &Path, input: &Value) -> Result<Value, String> {
    let key = vault_key(root)?;
    let query = input["query"].as_str().unwrap_or("").trim().to_lowercase();
    if query.len() > 512 {
        return Err("invalid_input".into());
    }
    let mut stmt=connection.prepare("SELECT r.id,r.title,r.audience,r.stage,j.status,r.created_at,json_extract(j.input_json,'$.reportPhase')
        FROM desktop_reports r JOIN ai_jobs_v2 j ON j.id=r.id
        WHERE r.vault_key=?1 AND (?2='' OR instr(lower(r.title),?2)>0 OR instr(lower(r.audience),?2)>0)
        ORDER BY r.created_at DESC,r.rowid DESC LIMIT 100").map_err(err)?;
    let items=stmt.query_map(params![key,query],|r|Ok(json!({"reportId":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,
        "audience":r.get::<_,String>(2)?,"stage":r.get::<_,String>(3)?,"jobStatus":r.get::<_,String>(4)?,"createdAt":r.get::<_,String>(5)?,"generationPhase":r.get::<_,Option<String>>(6)?.filter(|p| matches!(p.as_str(),"compression"|"tasks"|"extras"|"polish"))})))
        .map_err(err)?.collect::<Result<Vec<_>,_>>().map_err(err)?;
    Ok(json!({"reports":items}))
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

fn editable(
    connection: &Connection,
    root: &Path,
    report_id: &str,
    input: &Value,
    require_exact_file: bool,
) -> Result<(Request, Candidate, Vec<report::Section>), String> {
    let key = vault_key(root)?;
    let (hash, request, candidate): (String, String, String) = connection
        .query_row(
            "SELECT file_hash,request_json,candidate_json FROM desktop_reports
         WHERE id=? AND vault_key=? AND stage='saved'",
            params![report_id, key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("report_not_found")?;
    let current = status(connection, root, report_id)?;
    let available = current["fileHash"].as_str().or_else(|| {
        if require_exact_file {
            None
        } else {
            current["copyBaseHash"].as_str()
        }
    });
    if input["baseHash"].as_str() != Some(hash.as_str()) || available != Some(hash.as_str()) {
        return Err("external_conflict".into());
    }
    let request: Request = serde_json::from_str(&request).map_err(err)?;
    let prior: Candidate = serde_json::from_str(&candidate).map_err(err)?;
    let edits: Vec<report::Section> =
        serde_json::from_value(input["sections"].clone()).map_err(|_| "invalid_input")?;
    if !edits.iter().any(|s| !s.toc && !s.body.trim().is_empty())
        || edits.len() > prior.sections.len()
        || edits.iter().map(|s| s.body.len()).sum::<usize>() > 80_000
    {
        return Err("invalid_input".into());
    }
    let mut cursor = prior.sections.iter();
    for edit in &edits {
        if edit.title.trim().is_empty()
            || edit.title.chars().count() > 160
            || edit.title.contains(['\r', '\n'])
            || (edit.toc && !edit.body.is_empty())
            || (!edit.toc && edit.body.trim().is_empty())
            || !cursor.any(|item| item.id == edit.id && item.toc == edit.toc)
        {
            return Err("invalid_input".into());
        }
    }
    Ok((request, prior, edits))
}

fn same_claim_text(before: &str, after: &str) -> bool {
    if before == after {
        return true;
    }
    let bullet_set = |body: &str| -> Option<std::collections::BTreeSet<String>> {
        body.lines()
            .map(|line| line.strip_prefix("- ").map(str::to_owned))
            .collect()
    };
    let a = bullet_set(before);
    a.is_some() && a == bullet_set(after)
}

fn revised_candidate(mut prior: Candidate, sections: Vec<report::Section>) -> Candidate {
    let preserved = sections
        .iter()
        .filter(|edit| {
            !edit.toc
                && prior
                    .sections
                    .iter()
                    .any(|old| edit.id == old.id && same_claim_text(&old.body, &edit.body))
        })
        .map(|edit| edit.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    prior.evidence.retain(|binding| {
        if preserved.contains(binding.block_id.as_str()) {
            return true;
        }
        binding.rendered_line.as_deref().is_some_and(|line| {
            sections.iter().any(|section| {
                !section.toc
                    && section.id == binding.block_id
                    && section
                        .body
                        .lines()
                        .all(|current| current.starts_with("- "))
                    && section.body.lines().any(|current| current == line)
            })
        })
    });
    prior.review_notes.retain_mut(|note| {
        if let Some(section) = sections.iter().find(|section| section.id == note.block_id) {
            if preserved.contains(note.block_id.as_str()) {
                note.title.clone_from(&section.title);
                return true;
            }
        }
        false
    });
    prior.sections = sections;
    prior
}

fn verify_cleanup_preview(
    connection: &Connection,
    report_id: &str,
    input: &Value,
    sections: &[report::Section],
) -> Result<(), String> {
    let Some(preview_id) = input.get("previewHash").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let preview_id = preview_id.as_str().ok_or("invalid_input")?;
    let base = input["baseHash"].as_str().ok_or("invalid_input")?;
    let expected = digest(&serde_json::to_vec(sections).map_err(err)?);
    let eligible: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM desktop_report_cleanup_previews WHERE
         preview_id=? AND report_id=? AND base_hash=? AND candidate_hash=?)",
            params![preview_id, report_id, base, expected],
            |row| row.get(0),
        )
        .map_err(err)?;
    if !eligible {
        return Err("stale_cleanup_preview".into());
    }
    Ok(())
}

fn save_copy(app: &NativeApplication, input: &Value) -> Result<Value, String> {
    let parent = id(input)?;
    let copy_id = input["operationId"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .map(|u| u.to_string())
        .ok_or("invalid_input")?;
    let key = vault_key(&app.vault)?;
    let mut connection = database::open(&app.db_path)?;
    let signature = digest(&serde_json::to_vec(input).map_err(err)?);
    let tx = database::immediate_transaction(&mut connection)?;
    let previous: Option<Option<String>> = tx
        .query_row(
            "SELECT edit_signature FROM desktop_reports WHERE id=? AND vault_key=?",
            params![copy_id, key],
            |row| row.get(0),
        )
        .optional()
        .map_err(err)?;
    if let Some(previous) = previous {
        if previous.as_deref() != Some(&signature) {
            return Err("operation_conflict".into());
        }
    } else {
        let (request, prior, sections) = editable(&tx, &app.vault, &parent, input, false)?;
        verify_cleanup_preview(&tx, &parent, input, &sections)?;
        let suffix = if request.locale == "ko" {
            "수정본"
        } else {
            "Revised copy"
        };
        let mut candidate = revised_candidate(prior, sections);
        candidate.title = format!("{} · {suffix}", candidate.title);
        let md = report::render(&request, &copy_id, &candidate.title, &candidate.sections);
        tx.execute("INSERT INTO desktop_reports(id,vault_key,request_json,sources_json,audience,title,stage,candidate_json,markdown,edit_signature)
            VALUES(?,?,?,'[]',?,?,'save_pending',?,?,?)",params![copy_id,key,serde_json::to_string(&request).map_err(err)?,request.audience,
            candidate.title,serde_json::to_string(&candidate).map_err(err)?,md,signature]).map_err(err)?;
        // A copy is ready to persist without model work. The same journal and idempotent
        // write are used even if the application stops here.
        tx.execute("INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,result_interface,execution_outcome)
            VALUES(?1,?2,'report',?1,'failed','report_writer','succeeded')",params![copy_id,report::KIND]).map_err(err)?;
    }
    tx.commit().map_err(err)?;
    save(&app.db_path, &app.vault, &app.semantic, &copy_id, None)?;
    status(&connection, &app.vault, &copy_id)
}

#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct CleanupOutput {
    sections: Vec<CleanupSection>,
}
#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CleanupSection {
    id: String,
    order: Vec<usize>,
}

enum CleanupMode {
    Bullets,
    Paragraphs,
    Frozen,
}

fn cleanup_units(body: &str) -> (CleanupMode, Vec<&str>) {
    let lines = body.lines().collect::<Vec<_>>();
    if lines.iter().all(|line| line.starts_with("- ")) {
        return (CleanupMode::Bullets, lines);
    }
    let paragraphs = body.split("\n\n").collect::<Vec<_>>();
    // Limit cleanup to plain one-line prose. Mixed Markdown is safely preserved verbatim.
    if paragraphs.iter().all(|p| {
        !p.is_empty()
            && p.trim() == *p
            && !p.contains([
                '\r', '\n', '\t', '#', '<', '>', '|', '[', ']', '*', '`', '~', '\\', '_',
            ])
            && p.starts_with(char::is_alphabetic)
    }) {
        return (CleanupMode::Paragraphs, paragraphs);
    }
    (CleanupMode::Frozen, vec![])
}

// A generated lead-in remains fixed and is never sent to cleanup as a bullet.
fn cleanup_body(body: &str) -> (&str, &str) {
    body.split_once("\n\n")
        .filter(|(lead, rest)| {
            [
                TRANSITION_OVERVIEW_KO,
                TRANSITION_DETAILS_KO,
                TRANSITION_OVERVIEW_EN,
                TRANSITION_DETAILS_EN,
            ]
            .contains(lead)
                && !rest.is_empty()
                && rest.lines().all(|line| line.starts_with("- "))
        })
        .map_or(("", body), |(_, rest)| {
            (&body[..body.len() - rest.len()], rest)
        })
}

fn cleanup_input(edits: &[report::Section]) -> Value {
    let sections = edits
        .iter()
        .filter(|section| !section.toc)
        .map(|section| {
            let (_, body) = cleanup_body(&section.body);
            let (kind, lines) = cleanup_units(body);
            let mode = match kind {
                CleanupMode::Bullets => "bullets",
                CleanupMode::Paragraphs => "paragraphs",
                CleanupMode::Frozen => "frozen",
            };
            json!({"id":section.id,"lines":lines,"mode":mode})
        })
        .collect::<Vec<_>>();
    json!({"sections":sections})
}

fn apply_cleanup(
    edits: Vec<report::Section>,
    output: CleanupOutput,
) -> Result<Vec<report::Section>, String> {
    if output.sections.len() != edits.iter().filter(|s| !s.toc).count() {
        return Err("invalid_result".into());
    }
    let mut suggestions = output.sections.into_iter();
    edits
        .into_iter()
        .map(|mut original| {
            if original.toc {
                return Ok(original);
            }
            let suggestion = suggestions.next().ok_or("invalid_result")?;
            if suggestion.id != original.id {
                return Err("invalid_result".into());
            }
            let (prefix, body) = cleanup_body(&original.body);
            let (mode, lines) = cleanup_units(body);
            if matches!(mode, CleanupMode::Frozen) {
                if !suggestion.order.is_empty() {
                    return Err("invalid_result".into());
                }
                return Ok(original);
            }
            if matches!(mode, CleanupMode::Paragraphs)
                && !suggestion.order.windows(2).all(|pair| pair[0] < pair[1])
            {
                return Err("invalid_result".into());
            }
            let mut indexes = std::collections::HashSet::new();
            let mut kept = std::collections::HashSet::new();
            let mut result = vec![];
            for index in suggestion.order {
                if !indexes.insert(index) {
                    return Err("invalid_result".into());
                }
                let line = *lines.get(index).ok_or("invalid_result")?;
                kept.insert(line);
                result.push(line);
            }
            if lines.iter().any(|line| !kept.contains(line)) {
                return Err("invalid_result".into());
            }
            if matches!(mode, CleanupMode::Paragraphs) {
                let mut first = std::collections::HashSet::new();
                if lines
                    .iter()
                    .enumerate()
                    .any(|(index, line)| first.insert(line) && !indexes.contains(&index))
                {
                    return Err("invalid_result".into());
                }
            }
            if result == lines {
                return Ok(original);
            }
            original.body = format!(
                "{prefix}{}",
                result.join(if matches!(mode, CleanupMode::Paragraphs) {
                    "\n\n"
                } else {
                    "\n"
                })
            );
            Ok(original)
        })
        .collect()
}

pub(super) async fn preview_cleanup(app: &NativeApplication, input: Value) -> NativeResponse {
    let outcome=async {
        let report_id=id(&input)?;
        let (_,_,edits)=editable(&database::open(&app.db_path)?,&app.vault,&report_id,&input,true)?;
        let body = cleanup_input(&edits);
        if body.to_string().len()+1000>settings::context_size_bytes(&app.settings_path)? {return Err("context_limit".into());}
        let controller = AgentController::for_operation(&app.settings_path, "report_cleanup")
            .map_err(|_| "provider_configuration_required")?;
        let tracking = super::foreground_jobs::Tracking::start(
            &app.db_path, &app.jobs, "report_cleanup", controller.model(), json!({"reportId":report_id}),
        )?;
        let preview = async {
            tracking.call_started()?;
            let payload:Value = tokio::select! {
                _ = tracking.token.cancelled() => return Err("cancelled".into()),
                outcome = async {
                    let request = controller.json_body("report_cleanup", body, json!({}))
                        .map_err(|_| "generation_failed")?;
                    let response = controller.send(request, Some(&tracking.token)).await
                        .map_err(|_| "generation_failed")?;
                    if !response.status().is_success(){return Err("generation_failed");}
                    response.json().await.map_err(|_|"invalid_result")
                } => outcome?
            };
            tracking.call_completed()?;
            let raw=payload["choices"][0]["message"]["content"].as_str().filter(|v|v.len()<100_000).ok_or("invalid_result")?;
            let value:Value=serde_json::from_str(raw).map_err(|_|"invalid_result")?;
            agents::validate_operation_json_output("report_cleanup",&value).map_err(|_|"invalid_result")?;
            let output:CleanupOutput=serde_json::from_value(value).map_err(|_|"invalid_result")?;
            let reviewed=apply_cleanup(edits,output)?;
            let mut connection = database::open(&app.db_path)?;
            let tx = database::immediate_transaction(&mut connection)?;
            editable(&tx, &app.vault, &report_id, &input, true)?;
            let active: bool = tx.query_row("SELECT status='running' FROM ai_jobs_v2 WHERE id=?",
                [&tracking.id], |row| row.get(0)).map_err(err)?;
            if !active || tracking.token.is_cancelled() {
                return Err("cancelled".into());
            }
            let preview_id = Uuid::new_v4().to_string();
            let base_hash = input["baseHash"].as_str().ok_or("invalid_input")?;
            let candidate_hash = digest(&serde_json::to_vec(&reviewed).map_err(err)?);
            tx.execute("INSERT INTO desktop_report_cleanup_previews(preview_id,report_id,base_hash,candidate_hash) VALUES(?,?,?,?)",
                params![preview_id,report_id,base_hash,candidate_hash]).map_err(err)?;
            tx.execute("DELETE FROM desktop_report_cleanup_previews WHERE report_id=?1 AND rowid NOT IN
                (SELECT rowid FROM desktop_report_cleanup_previews WHERE report_id=?1 ORDER BY rowid DESC LIMIT 20)",
                [&report_id]).map_err(err)?;
            tx.commit().map_err(err)?;
            Ok(json!({"sections":reviewed, "previewHash":preview_id}))
        }.await;
        tracking.finish(preview.as_ref().err().map(String::as_str))?;
        if tracking.token.is_cancelled() {
            return Err("cancelled".into());
        }
        preview
    }.await;
    response(outcome)
}

pub(super) fn execute(app: &NativeApplication, name: &str, input: Value) -> NativeResponse {
    let result = (|| {
        if app.vault_setup_required {
            return Err("vault_unavailable".into());
        }
        let connection = database::open(&app.db_path)?;
        match name {
            "report.taskCandidates" => candidates(&connection, &input),
            "report.list" => list(&connection, &app.vault, &input),
            "report.open" | "report.status" => status(&connection, &app.vault, &id(&input)?),
            "report.generate" => generate(app, input),
            "report.saveCopy" => save_copy(app, &input),
            "report.applyEdit" => {
                let report_id = id(&input)?;
                let (_, _, edits) = editable(&connection, &app.vault, &report_id, &input, true)?;
                verify_cleanup_preview(&connection, &report_id, &input, &edits)?;
                Err("safe_replace_unavailable".into())
            }
            "report.cancel" => {
                let id = id(&input)?;
                status(&connection, &app.vault, &id)?;
                jobs::cancel(&app.db_path, &app.jobs, &id).map_err(|_| "save_not_ready")?;
                status(&connection, &app.vault, &id)
            }
            "report.retrySave" => {
                let id = id(&input)?;
                save(&app.db_path, &app.vault, &app.semantic, &id, None)?;
                status(&connection, &app.vault, &id)
            }
            _ => Err("invalid_input".into()),
        }
    })();
    response(result)
}

fn response(result: Result<Value, String>) -> NativeResponse {
    match result {
        Ok(body) => NativeResponse { status: 200, body },
        Err(e) if e.starts_with("missing_task:") => NativeResponse {
            status: 404,
            body: json!({"detail":"missing_task","taskId":&e["missing_task:".len()..]}),
        },
        Err(e) => NativeResponse {
            status: match e.as_str() {
                "report_not_found" | "missing_task" => 404,
                "operation_conflict"
                | "save_not_ready"
                | "external_conflict"
                | "safe_replace_unavailable"
                | "stale_cleanup_preview"
                | "cancelled" => 409,
                "vault_unavailable" => 503,
                "invalid_input" | "context_limit" => 400,
                _ => 500,
            },
            body: json!({"detail":if e.contains(' '){ "report_storage_error".to_string() }else{ e }}),
        },
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_report_dtos_match_canonical_wire_schema() {
        use crate::agents::contracts::assert_native_shape;
        assert_native_shape::<report::ModelOutput>("report_writer");
        assert_native_shape::<Verification>("report_verifier");
        assert_native_shape::<ExtraSelection>("report_extra_selector");
        assert_native_shape::<Polish>("report_polish");
        assert_native_shape::<CleanupOutput>("report_cleanup");
    }

    use super::*;
    use std::io::{BufRead, Read, Write};

    #[test]
    fn collector_reads_persisted_selected_run_report_as_context_only() {
        use crate::application::{
            task_execution_service::TaskExecutionApplicationService,
            task_service::TaskApplicationService,
        };
        let (root, app) = fixture();
        let tasks = TaskApplicationService::new(&app.db_path);
        let task = tasks.execute("task.create", &json!({"operationId":"task","inputText":"Synthetic task", "title":"Synthetic task","detail":"Synthetic scope"})).unwrap()["id"].as_str().unwrap().to_owned();
        tasks.execute("task.transition",&json!({"operationId":"start","taskId":task,"expectedTaskRevision":1,"to":"in_progress"})).unwrap();
        let session = tasks
            .execute(
                "task.work-session.create",
                &json!({"operationId":"session","taskId":task,"title":"Fixture work"}),
            )
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        tasks.execute("task.work-session.update",&json!({"operationId":"settings","taskId":task,"sessionId":session,"title":"Fixture work","provider":"codex","model":"fixture-model","approvalMode":"auto","approvalsReviewer":"user","workspacePath":root.path().to_string_lossy()})).unwrap();
        let service = TaskExecutionApplicationService::new(&app.db_path);
        let prepared = service.prepared(&task, &session).unwrap();
        service.bind_thread(&prepared, &json!({"id":"fixture-thread","model":"fixture-model","cwd":prepared.cwd,"approvalPolicy":"on-request","sandbox":"workspace-write"}),true).unwrap();
        let make_run = |key: &str, finish: &str, text: &str| {
            let (run,_) = service.create_run(&json!({"taskId":task,"sessionId":session,"operationId":key,"instruction":"Inspect fixture","settingsRevision":prepared.settings_revision})).unwrap();
            let id = run["selectedRun"]["id"].as_str().unwrap().to_owned();
            service.mark_dispatch_recorded(&id).unwrap();
            service
                .accept_turn(&id, "fixture-thread", &format!("turn-{key}"))
                .unwrap();
            service
                .complete_item(
                    &id,
                    &json!({"id":"final","type":"agentMessage","phase":"final_answer","text":text}),
                    1,
                )
                .unwrap();
            service.finish_turn(&id, &json!({"status":finish})).unwrap();
            id
        };
        let good_text = format!("저장된 최종 보고서 {}", "가".repeat(1_000));
        let good = make_run("good", "completed", &good_text);
        let past = make_run("past", "completed", "Unselected period final report.");
        let failed = make_run("failed", "failed", "Failed run final report.");
        let c = database::open(&app.db_path).unwrap();
        for (id, date) in [
            (&good, "2026-12-02"),
            (&past, "2026-11-28"),
            (&failed, "2026-12-03"),
        ] {
            c.execute(
                "UPDATE task_work_session_runs SET finished_at=? WHERE id=?",
                params![date, id],
            )
            .unwrap();
        }
        let mut raw = projected_request(&task);
        raw["startDate"] = json!("2026-12-01");
        raw["endDate"] = json!("2026-12-05");
        let request: Request = serde_json::from_value(raw).unwrap();
        let sources = WikiEvidenceCollector.collect(&c, &request, 65_536).unwrap();
        let run_sources = sources
            .iter()
            .filter(|s| s.kind == SourceKind::RunFinalReport)
            .collect::<Vec<_>>();
        assert_eq!(run_sources.len(), 1);
        assert!(run_sources[0]
            .locator
            .starts_with(&format!("run:{good}:revision:")));
        assert!(run_sources[0].text.starts_with("저장된 최종 보고서"));
        assert!(run_sources[0].text.len() < good_text.len());
        assert!(run_sources[0].in_period);
        assert!(sources
            .iter()
            .all(|s| !s.text.contains("Failed run final report")
                && !s.text.contains("Unselected period final report")));
        let bad: ModelOutput = serde_json::from_value(json!({"sections":[{
            "blockId": request.blocks[0].id(), "claimIds":[], "claims":[
            {"id":"model-assertion","status":"confirmed","kind":"fact","text":"저장된 최종 보고서","sourceId":run_sources[0].id,"quote":"저장된 최종 보고서"},
            {"id":"background-assertion","status":"confirmed","kind":"background","text":"저장된 최종 보고서","sourceId":run_sources[0].id,"quote":"저장된 최종 보고서"}
        ]}]})).unwrap();
        let result = report::candidate(&request, &sources, bad).unwrap();
        assert!(result.evidence.is_empty());
        assert!(result.sections.is_empty());
    }

    #[test]
    fn omission_classification_distinguishes_empty_source_type_period_and_local_checks() {
        let mut source = Source {
            id: "fixture".into(),
            task_id: "task".into(),
            title: "Task".into(),
            kind: SourceKind::Specification,
            historical_outcome: false,
            activity: None,
            compression_budget: None,
            locator: "fixture".into(),
            event_date: None,
            in_period: false,
            text: "Fixture source.".into(),
        };
        let code =
            |source: &Source, proposed| missing_task_reason(std::slice::from_ref(source), proposed);
        assert_eq!(missing_task_reason(&[], 0), "no_collected_evidence");
        assert_eq!(code(&source, 0), "no_progress_evidence_type");
        source.kind = SourceKind::WorkLog;
        assert_eq!(code(&source, 0), "no_progress_evidence_period");
        source.in_period = true;
        assert_eq!(code(&source, 0), "draft_no_claims");
        assert_eq!(code(&source, 2), "local_check_no_claims");
        source.text.clear();
        assert_eq!(code(&source, 0), "no_collected_evidence");
    }

    #[test]
    fn existing_cleanup_preserves_a_fixed_transition_and_all_bullets() {
        let section = report::Section {
            id: "task".into(),
            title: "Task".into(),
            body: format!("{TRANSITION_DETAILS_EN}\n\n- First.\n- Second."),
            toc: false,
        };
        let input = cleanup_input(std::slice::from_ref(&section));
        assert_eq!(
            input["sections"][0]["lines"],
            json!(["- First.", "- Second."])
        );
        let output = CleanupOutput {
            sections: vec![CleanupSection {
                id: "task".into(),
                order: vec![1, 0],
            }],
        };
        let edited = apply_cleanup(vec![section], output).unwrap();
        assert_eq!(
            edited[0].body,
            format!("{TRANSITION_DETAILS_EN}\n\n- Second.\n- First.")
        );
    }

    #[test]
    fn response_diagnostics_never_forward_provider_content() {
        assert_eq!(
            response_diagnostic(&ResponseStage::Draft.invalid("content_schema")),
            Some(json!({"stage":"draft","reason":"content_schema"}))
        );
        assert_eq!(
            response_diagnostic(&ResponseStage::Verification.invalid("unknown_claim_id")),
            Some(json!({"stage":"verification","reason":"unknown_claim_id"}))
        );
        for value in [
            "invalid_result",
            "invalid_result:draft:content_schema:pretend-private",
            "invalid_result:pretend-private:content_schema",
            "invalid_result:verification:section_contract",
        ] {
            assert_eq!(response_diagnostic(value), None);
        }
    }

    #[test]
    fn partial_draft_quarantines_bad_blocks_and_ambiguous_claim_ids() {
        let request: Request = serde_json::from_value(json!({
            "operationId":Uuid::new_v4(), "audience":"Lead", "tone":"Brief",
            "locale":"en", "startDate":"2026-12-01", "endDate":"2026-12-02",
            "blocks":[
                {"type":"task","id":"good","taskId":"t","intent":"report","emphasis":""},
                {"type":"extra","id":"bad","title":"Summary","instruction":"Summarize","taskIds":null}
            ]
        })).unwrap();
        let make_claim = |id| json!({"id":id,"status":"confirmed","kind":"fact","text":"Record","sourceId":"s1","quote":"Record"});
        let draft = DraftEnvelope {
            sections: vec![
                json!({"blockId":"good","claims":[make_claim("kept"),make_claim("duplicate")],"claimIds":[]}),
                json!({"blockId":"bad","claims":[make_claim("duplicate")],"claimIds":[]}),
                json!({"blockId":"unrequested","private":"PRIVATE_UNREVIEWED"}),
            ],
        };
        let (output, notes) = screen_draft(draft, &request, &[]);
        assert_eq!(output.sections.len(), 1);
        assert_eq!(output.sections[0].claims.len(), 1);
        assert_eq!(output.sections[0].claims[0].id, "kept");
        assert!(notes
            .iter()
            .any(|n| n.block_id == "good" && n.code == "invalid_section_omitted"));
        assert!(notes
            .iter()
            .any(|n| n.block_id == "bad" && n.code == "invalid_section_omitted"));
        assert!(notes
            .iter()
            .any(|n| n.block_id.is_empty() && n.code == "unknown_section_omitted"));
        assert!(!serde_json::to_string(&notes)
            .unwrap()
            .contains("PRIVATE_UNREVIEWED"));
    }

    #[test]
    fn only_missing_unused_draft_collections_are_normalized() {
        let request: Request = serde_json::from_value(json!({
            "operationId":Uuid::new_v4(), "audience":"Lead", "tone":"Brief",
            "locale":"en", "startDate":"2026-12-01", "endDate":"2026-12-02",
            "blocks":[
                {"type":"task","id":"task","taskId":"t","intent":"report","emphasis":""},
                {"type":"extra","id":"summary","title":"Summary","instruction":"Summarize","taskIds":null}
            ]
        })).unwrap();
        let check = |task, summary| {
            screen_draft(
                DraftEnvelope {
                    sections: vec![task, summary],
                },
                &request,
                &[],
            )
        };
        let (accepted, notes) = check(
            json!({"blockId":"task","claims":[]}),
            json!({"blockId":"summary","claimIds":["kept"]}),
        );
        assert_eq!(accepted.sections.len(), 2);
        assert!(notes.is_empty());

        for (task, summary) in [
            (
                json!({"blockId":"task","claimIds":[]}),
                json!({"blockId":"summary","claims":[]}),
            ),
            (
                json!({"blockId":"task","claims":null}),
                json!({"blockId":"summary","claimIds":"kept"}),
            ),
            (
                json!({"blockId":"task","claims":[],"claimIds":null}),
                json!({"blockId":"summary","claimIds":[],"claims":null}),
            ),
            (
                json!({"blockId":"task","claims":[],"claimIds":["forbidden"]}),
                json!({"blockId":"summary","claimIds":[],"claims":[{"id":"bad","status":"confirmed","kind":"fact","text":"Record","quote":"Record","sourceId":"s1"}]}),
            ),
            (
                json!({"blockId":"task","claims":[],"unexpected":true}),
                json!({"blockId":"summary","claimIds":[],"unexpected":true}),
            ),
        ] {
            let (rejected, notes) = check(task, summary);
            assert!(rejected.sections.is_empty());
            assert_eq!(notes.len(), 2);
            assert!(notes
                .iter()
                .all(|note| note.code == "invalid_section_omitted"));
        }
    }

    fn fixture() -> (tempfile::TempDir, NativeApplication) {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let temp = repo.join(".tmp");
        std::fs::create_dir_all(&temp).unwrap();
        let fixture = tempfile::tempdir_in(temp).unwrap();
        let app = NativeApplication::isolated(
            &fixture.path().join("vault"),
            &fixture.path().join("app.db"),
        )
        .unwrap();
        (fixture, app)
    }

    fn task_fixture(conn: &Connection, id: &str, state: &str) {
        conn.execute("INSERT INTO tasks(id,state,created_at,last_user_activity_at) VALUES(?1,?2,'2025-10-01','2025-10-01')",params![id,state]).unwrap();
        conn.execute("INSERT INTO task_revisions(task_id,revision,title,detail,content_hash,created_at) VALUES(?1,1,?1,'Plan the migration.','hash','2025-10-01')",[id]).unwrap();
    }

    fn projected_request(task: &str) -> Value {
        json!({"operationId":Uuid::new_v4(),"audience":"Lead","tone":"Brief","locale":"ko",
            "periodMode":"custom","startDate":"2025-10-01","endDate":"2025-10-01",
            "blocks":[{"type":"task","id":"task","taskId":task,"intent":"report","emphasis":""}]})
    }

    #[tokio::test]
    async fn picker_and_generation_share_current_task_eligibility() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        for (id, state) in [
            ("doing", "in_progress"),
            ("done", "completed"),
            ("refining", "task"),
            ("old", "task"),
            ("backlog", "task"),
            ("held", "on_hold"),
            ("closed", "task"),
        ] {
            task_fixture(&conn, id, state);
        }
        for id in ["refining", "old", "backlog", "held", "closed", "doing"] {
            conn.execute(
                "INSERT INTO refinement_sessions(id,task_id,state) VALUES(?1,?1,?2)",
                params![
                    id,
                    if id == "closed" {
                        "completed"
                    } else {
                        "active"
                    }
                ],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO task_refinements (task_id,revision) VALUES('old',1)",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE tasks SET execution_backlog=1 WHERE id='backlog'",
            [],
        )
        .unwrap();
        let dispatch = |name: &str, input| {
            app.execute_workflow(super::super::NativeOperation {
                name: name.into(),
                input,
            })
        };
        let picked = dispatch("report.taskCandidates", json!({})).await;
        assert_eq!(picked.status, 200, "{}", picked.body);
        let ids = picked.body["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["doing", "done", "refining"]);
        let refining = dispatch("report.taskCandidates", json!({"state":"refining"})).await;
        assert_eq!(refining.body["tasks"].as_array().unwrap().len(), 1);
        assert_eq!(refining.body["tasks"][0]["id"], "refining");
        let deleted = dispatch("task.delete", json!({"taskId":"doing"})).await;
        assert!(matches!(deleted.status, 200 | 204), "{}", deleted.body);
        let refused = dispatch("report.generate", projected_request("doing")).await;
        assert_eq!(refused.status, 404, "{}", refused.body);
        assert_eq!(
            refused.body,
            json!({"detail":"missing_task","taskId":"doing"})
        );
        let after = dispatch("report.taskCandidates", json!({})).await;
        assert!(after.body["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["id"] != "doing"));
        assert_eq!(
            conn.query_row("SELECT count(*) FROM desktop_reports", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM ai_jobs_v2 WHERE task_kind=?",
                [report::KIND],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn persisted_non_goals_are_exact_specification_evidence_at_provider_boundary() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn, "workshop", "in_progress");
        let non_goals = "Do not place order or pay without finance written approval.";
        let long_detail = "Earlier planning and other background. ".repeat(100);
        conn.execute("UPDATE task_revisions SET detail=?1,non_goals=?2 WHERE task_id='workshop' AND revision=1",params![long_detail,non_goals]).unwrap();
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('workshop-log','workshop','The current quotation is $540.','2025-10-01')",[]).unwrap();
        let mut input = projected_request("workshop"); input["locale"] = json!("en");
        let request:Request = serde_json::from_value(input).unwrap();
        let sources = WikiEvidenceCollector.collect(&conn,&request,65_536).unwrap();
        let boundary = sources.iter().find(|s| s.locator == "task:workshop:revision:1:non_goals").unwrap();
        assert_eq!(boundary.text,non_goals);
        assert_eq!(boundary.kind,SourceKind::Specification);
        assert_eq!(boundary.task_id,"workshop");
        assert!(sources.iter().any(|s|s.kind==SourceKind::WorkLog && s.text.contains("$540")));
        let detail = sources.iter().find(|s|s.locator=="task:workshop:revision:1").unwrap();
        assert!(!detail.text.is_empty() && detail.text.len()<=520);
        assert!(!detail.text.contains(non_goals));
        let claim = json!({"id":"gate","status":"confirmed","kind":"plan","text":non_goals,"sourceId":boundary.id,"quote":non_goals});
        let responses = [json!({"sections":[{"blockId":"task","claims":[claim.clone()],"claimIds":[]}]}),json!({"confirmedClaimIds":["gate"],"confirmedHeadingBlockIds":[]})];
        let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        settings::save_provider(&app.settings_path,&json!({"base_url":format!("http://{}",listener.local_addr().unwrap()),"model":"fixture","api_key":"fixture"})).unwrap();
        let observed=tokio::spawn(async move {
            let mut requests:Vec<Value>=Vec::new();
            for response in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes=Vec::new(); let mut buf=[0u8;4096];
                let (end,len)=loop {
                    let n=socket.read(&mut buf).await.unwrap(); assert!(n>0); bytes.extend_from_slice(&buf[..n]);
                    if let Some(end)=bytes.windows(4).position(|w|w==b"\r\n\r\n") {
                        let len=String::from_utf8_lossy(&bytes[..end]).lines().find_map(|line|line.to_ascii_lowercase().strip_prefix("content-length:").map(|x|x.trim().parse::<usize>().unwrap())).unwrap();
                        if bytes.len()>=end+4+len {break (end,len);}
                    }
                };
                requests.push(serde_json::from_slice(&bytes[end+4..end+4+len]).unwrap());
                let body=json!({"choices":[{"message":{"content":response.to_string()}}]}).to_string();
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).as_bytes()).await.unwrap();
            }
            requests
        });
        let (output, _notes)=write_and_verify_task(&app.settings_path,&request,&sources,&CancellationToken::new()).await.unwrap();
        let requests=tokio::time::timeout(std::time::Duration::from_secs(3),observed).await.expect("expected default verifier call").unwrap();
        assert_eq!(requests.len(),2);
        let writer_input:Value=serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
        let supplied=writer_input["sources"].as_array().unwrap().iter().find(|s|s["id"]==boundary.id).unwrap();
        assert_eq!(supplied["locator"],boundary.locator);
        assert_eq!(supplied["text"],non_goals);
        let verifier_input:Value=serde_json::from_str(requests[1]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(verifier_input["claims"][0]["quote"],non_goals);
        assert_eq!(verifier_input["claims"][0]["sourceId"],boundary.id);
        let candidate=report::candidate(&request,&sources,output).unwrap();
        assert_eq!(candidate.evidence.len(),1);
        assert_eq!(candidate.evidence[0].locator,boundary.locator);
        assert_eq!(candidate.evidence[0].quote,non_goals);
        assert!(candidate.sections[0].body.contains(non_goals));
        assert!(candidate.sections[0].body.contains("Plan:"));
    }

    #[test]
    fn evidence_window_precedes_limit_and_includes_completion_report_with_unicode_boundary() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn, "task-1", "in_progress");
        for i in 0..72 {
            conn.execute(
                "INSERT INTO task_work_log_entries(id,task_id,body,created_at)
                VALUES(?1,'task-1','A later entry.','2026-01-01')",
                [format!("later-{i}")],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO task_work_log_entries(id,task_id,body,created_at)
            VALUES('in-window','task-1','This is the report period.','2025-10-01')",
            [],
        )
        .unwrap();
        let recorded = format!("완료 보고 문장。{}", "가".repeat(1_000));
        conn.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at)
            VALUES('done','task-1',1,'',?1,'done-operation','2025-10-01')",[recorded]).unwrap();
        conn.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at)
            VALUES('outside','task-1',1,'','Outside the period.','outside-operation','2026-01-01')", []).unwrap();
        let request = serde_json::from_value(projected_request("task-1")).unwrap();
        let sources = WikiEvidenceCollector
            .collect(&conn, &request, 64_000)
            .unwrap();
        assert!(sources
            .iter()
            .any(|s| s.locator == "work_log:in-window" && s.in_period));
        assert!(sources
            .iter()
            .any(|s| s.locator == "work_log:later-0" && !s.in_period));
        let report = sources
            .iter()
            .find(|s| s.kind == SourceKind::CompletionReport)
            .unwrap();
        assert!(report.text.starts_with("완료 보고 문장。"));
        assert!(report.text.len() <= 1_300);
        assert!(report.in_period);
        assert_eq!(report.locator, "completion:done:report");
        assert_eq!(
            WikiEvidenceCollector
                .collect(&conn, &request, 10_000)
                .unwrap_err(),
            "context_limit"
        );
    }

    fn prepare(app: &NativeApplication, id: &str) {
        let conn = database::open(&app.db_path).unwrap();
        let request = json!({"operationId":id,"audience":"Lead","tone":"Brief","locale":"en","periodMode":"week","startDate":"2026-11-25","endDate":"2026-12-01","blocks":[
            {"type":"task","id":"task","taskId":"task-1","intent":"report","emphasis":""}]});
        let md = format!(
            "---\n{}\n---\n\n# Private report\n\npaleorchid251\n",
            report::MARKER
        );
        let candidate = json!({"title":"Private report","sections":[{"id":"task","title":"Task","body":"- Checked.","toc":false}],"reviewNotes":[],"evidence":[]});
        conn.execute("INSERT INTO desktop_reports(id,vault_key,request_json,sources_json,audience,title,stage,candidate_json,markdown) VALUES(?,?,?,'[]','Lead','Private report','save_pending',?,?)",params![id,vault_key(&app.vault).unwrap(),request.to_string(),candidate.to_string(),md]).unwrap();
        conn.execute("INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,result_interface,worker_id) VALUES(?1,?2,'report',?1,'running','report_writer','previous-worker')",params![id,report::KIND]).unwrap();
        ensure_directory(&app.vault).unwrap();
        std::fs::write(app.vault.join(location(id)), md).unwrap();
    }

    #[test]
    fn titled_reports_disambiguate_and_keep_their_persisted_path() {
        let (_root, app) = fixture();
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        let connection = database::open(&app.db_path).unwrap();
        for id in [&first, &second] {
            prepare(&app, id);
            std::fs::remove_file(app.vault.join(location(id))).unwrap();
            connection.execute(
                "UPDATE desktop_reports SET title='주간: 보고서', markdown=replace(markdown, ?, ?) WHERE id=?",
                params![report::MARKER,format!("{}\nreport_id: {id}", report::MARKER),id],
            ).unwrap();
            save(
                &app.db_path,
                &app.vault,
                &app.semantic,
                id,
                Some("previous-worker"),
            )
            .unwrap();
        }
        let date = chrono::Local::now().format("%y%m%d");
        let first_path = format!("Reports/Drafts/{date} 주간 보고서.md");
        let second_path = format!("Reports/Drafts/{date} 주간 보고서 (2).md");
        let reopened = database::open(&app.db_path).unwrap();
        assert_eq!(
            status(&reopened, &app.vault, &first).unwrap()["relativePath"],
            first_path
        );
        let second_status = status(&reopened, &app.vault, &second).unwrap();
        assert_eq!(second_status["relativePath"], second_path);
        let second_body = second_status["markdown"].as_str().unwrap();
        assert!(second_body.contains(&format!("report_id: {second}")));
        std::fs::remove_file(app.vault.join(&first_path)).unwrap();
        assert_eq!(
            saved_path(&app.vault, &second, "주간: 보고서", second_body).unwrap(),
            second_path
        );
        std::fs::write(
            app.vault.join(&second_path),
            "External edit without frontmatter",
        )
        .unwrap();
        assert_eq!(
            status(&reopened, &app.vault, &second).unwrap()["stage"],
            "external_conflict"
        );
        assert!(report::private_report(&second_path, ""));
    }

    async fn wait_for(app: &NativeApplication, id: &str, phase: &str) -> Value {
        tokio::time::timeout(std::time::Duration::from_secs(12), async {
            loop {
                let current =
                    status(&database::open(&app.db_path).unwrap(), &app.vault, id).unwrap();
                if current["stage"] == phase {
                    return current;
                }
                assert_ne!(
                    current["stage"],
                    "generation_failed",
                    "{:?}",
                    jobs::get(&app.db_path, id)
                );
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn durable_replay_recovers_exact_file_and_preserves_intervening_external_edit() {
        let (_root, app) = fixture();
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        prepare(&app, &first);
        prepare(&app, &second);
        std::fs::write(app.vault.join(location(&second)), "external edit").unwrap();
        let resumed = NativeApplication::isolated(&app.vault, &app.db_path).unwrap();
        let original = wait_for(&resumed, &first, "saved").await;
        let conflict = wait_for(&resumed, &second, "external_conflict").await;
        assert_eq!(
            jobs::get(&app.db_path, &first).unwrap()["status"],
            "completed"
        );
        assert_eq!(conflict["canRetrySave"], true);
        assert!(conflict["copyBaseHash"].is_null());
        assert!(original["copyBaseHash"].is_null());
        assert_eq!(
            std::fs::read_to_string(app.vault.join(location(&second))).unwrap(),
            "external edit"
        );
        assert_eq!(
            std::fs::read_dir(app.vault.join("Reports"))
                .unwrap()
                .count(),
            2
        );
        let edited = execute(
            &resumed,
            "report.saveCopy",
            json!({"reportId":first,"operationId":Uuid::new_v4(),
            "baseHash":original["fileHash"],"sections":[{"id":"task","title":"Reviewed","body":"- Edited.","toc":false}]}),
        );
        assert_eq!(edited.status, 200, "{}", edited.body);
        assert_eq!(edited.body["stage"], "saved");
        assert!(edited.body["markdown"]
            .as_str()
            .unwrap()
            .contains("Edited."));
        assert!(!std::fs::read_to_string(app.vault.join(location(&first)))
            .unwrap()
            .contains("Edited."));
    }

    #[tokio::test]
    async fn copy_after_external_edit_preserves_original_and_exact_evidence() {
        let (_root, app) = fixture();
        let original_id = Uuid::new_v4().to_string();
        let copy_id = Uuid::new_v4().to_string();
        prepare(&app, &original_id);
        let connection = database::open(&app.db_path).unwrap();
        let candidate = json!({
            "title":"Private report","reviewNotes":[],
            "sections":[
              {"id":"task","title":"Task","body":"- Kept bullet.\n- Replaced bullet.","toc":false},
              {"id":"deleted","title":"Excluded","body":"- Deleted bullet.","toc":false}],
            "evidence":[
              {"blockId":"task","claimId":"keep","sourceId":"a","locator":"test","quote":"Kept bullet.","renderedLine":"- Kept bullet."},
              {"blockId":"task","claimId":"changed","sourceId":"b","locator":"test","quote":"Replaced bullet.","renderedLine":"- Replaced bullet."},
              {"blockId":"deleted","claimId":"deleted","sourceId":"c","locator":"test","quote":"Deleted bullet.","renderedLine":"- Deleted bullet."}]
        });
        connection
            .execute(
                "UPDATE desktop_reports SET candidate_json=? WHERE id=?",
                params![candidate.to_string(), original_id],
            )
            .unwrap();
        save(
            &app.db_path,
            &app.vault,
            &app.semantic,
            &original_id,
            Some("previous-worker"),
        )
        .unwrap();
        let original = status(&connection, &app.vault, &original_id).unwrap();
        let mut edit = json!({"reportId":original_id,"operationId":copy_id,"baseHash":original["fileHash"],
            "sections":[{"id":"task","title":"Edited","body":"- Kept bullet.\n- New authored text.","toc":false}]});
        let denied = execute(&app, "report.applyEdit", edit.clone());
        assert_eq!(denied.body["detail"], "safe_replace_unavailable");
        let external = "External Obsidian edit";
        let original_path = app.vault.join(location(&original_id));
        std::fs::write(&original_path, external).unwrap();
        let reopened = execute(&app, "report.open", json!({"reportId":original_id})).body;
        assert_eq!(reopened["stage"], "external_conflict");
        assert_eq!(reopened["copyBaseHash"], original["fileHash"]);
        assert!(reopened["fileHash"].is_null());
        assert!(reopened["relativePath"].is_null());
        assert!(reopened["markdown"].is_null());
        edit["baseHash"] = reopened["copyBaseHash"].clone();
        assert_eq!(
            execute(&app, "report.applyEdit", edit.clone()).body["detail"],
            "external_conflict"
        );
        let copied = execute(&app, "report.saveCopy", edit.clone());
        let replay = execute(&app, "report.saveCopy", edit);
        assert_eq!(copied.body["stage"], "saved");
        assert_eq!(copied.body["reportId"], copy_id);
        assert_eq!(copied.body["evidence"].as_array().unwrap().len(), 1);
        assert_eq!(copied.body["evidence"][0]["claimId"], "keep");
        assert_eq!(copied.body, replay.body);
        assert_eq!(std::fs::read_to_string(original_path).unwrap(), external);
        assert_eq!(
            std::fs::read_dir(app.vault.join("Reports"))
                .unwrap()
                .count(),
            2
        );
    }

    #[test]
    fn copy_binds_the_exact_reviewed_preview_and_never_clobbers_destination() {
        let (_root, app) = fixture();
        let original_id = Uuid::new_v4().to_string();
        let copy_id = Uuid::new_v4().to_string();
        prepare(&app, &original_id);
        let connection = database::open(&app.db_path).unwrap();
        save(
            &app.db_path,
            &app.vault,
            &app.semantic,
            &original_id,
            Some("previous-worker"),
        )
        .unwrap();
        let original = status(&connection, &app.vault, &original_id).unwrap();
        let sections = json!([{"id":"task","title":"Task","body":"- Reviewed.","toc":false}]);
        let typed: Vec<report::Section> = serde_json::from_value(sections.clone()).unwrap();
        let token = Uuid::new_v4().to_string();
        let base = original["fileHash"].as_str().unwrap();
        connection.execute("INSERT INTO desktop_report_cleanup_previews(preview_id,report_id,base_hash,candidate_hash) VALUES(?,?,?,?)",
            params![token,original_id,base,digest(&serde_json::to_vec(&typed).unwrap())]).unwrap();
        let mut input = json!({"reportId":original_id,"operationId":copy_id,"baseHash":base,"sections":sections,"previewHash":token});
        input["sections"][0]["body"] = json!("- Tampered.");
        assert_eq!(
            execute(&app, "report.saveCopy", input.clone()).body["detail"],
            "stale_cleanup_preview"
        );
        input["sections"][0]["body"] = json!("- Reviewed.");
        let occupied = app.vault.join(location(&copy_id));
        std::fs::write(&occupied, "Unrelated external file").unwrap();
        let saved = execute(&app, "report.saveCopy", input);
        assert_eq!(saved.body["stage"], "external_conflict");
        assert_eq!(
            std::fs::read_to_string(occupied).unwrap(),
            "Unrelated external file"
        );
        assert_eq!(
            std::fs::read_to_string(app.vault.join(location(&original_id))).unwrap(),
            original["markdown"].as_str().unwrap()
        );
    }

    #[tokio::test]
    async fn cancelled_report_does_not_apply_candidate_or_restart_after_reopen() {
        let (root, app) = fixture();
        let id = Uuid::new_v4().to_string();
        prepare(&app, &id);
        let path = app.vault.join(location(&id));
        std::fs::remove_file(&path).unwrap();
        let conn = database::open(&app.db_path).unwrap();
        conn.execute("UPDATE ai_jobs_v2 SET status='queued' WHERE id=?1", [&id])
            .unwrap();
        let dispatch = |name: &str| {
            app.execute_workflow(super::super::NativeOperation {
                name: name.into(),
                input: json!({"reportId":id}),
            })
        };
        let cancellation = dispatch("report.cancel").await;
        assert_eq!(cancellation.status, 200, "{}", cancellation.body);
        assert_eq!(cancellation.body["stage"], "cancelled");
        assert_eq!(dispatch("report.retrySave").await.status, 409);
        drop(conn);
        drop(app);
        let reopened =
            NativeApplication::isolated(&root.path().join("vault"), &root.path().join("app.db"))
                .unwrap();
        let current = reopened
            .execute_workflow(super::super::NativeOperation {
                name: "report.status".into(),
                input: json!({"reportId":id}),
            })
            .await;
        assert_eq!(current.body["stage"], "cancelled");
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn prose_cleanup_keeps_first_occurrence_and_never_sends_deleted_or_generation_input() {
        let (_root, app) = fixture();
        let report_id = Uuid::new_v4().to_string();
        prepare(&app, &report_id);
        let connection = database::open(&app.db_path).unwrap();
        connection.execute("UPDATE desktop_reports SET candidate_json=json_insert(candidate_json,'$.sections[#]',
            json(?1)), request_json=json_set(request_json,'$.tone','GENERATION_MARKER') WHERE id=?2",
            params![json!({"id":"gone","title":"gone","body":"DELETED_MARKER","toc":false}).to_string(),report_id]).unwrap();
        save(
            &app.db_path,
            &app.vault,
            &app.semantic,
            &report_id,
            Some("previous-worker"),
        )
        .unwrap();
        let original = status(&connection, &app.vault, &report_id).unwrap();
        let input = json!({"reportId":report_id,"baseHash":original["fileHash"],
            "sections":[{"id":"task","title":"Edited","body":"First point.\n\nNext point.\n\nFirst point.","toc":false}]});
        let (_, _, edits) = editable(&connection, &app.vault, &report_id, &input, true).unwrap();
        let outbound = cleanup_input(&edits);
        assert_eq!(
            outbound,
            json!({"sections":[{"id":"task","mode":"paragraphs","lines":["First point.","Next point.","First point."]}]})
        );
        let output = |order| CleanupOutput {
            sections: vec![CleanupSection {
                id: "task".into(),
                order,
            }],
        };
        let cleaned = apply_cleanup(edits.clone(), output(vec![0, 1])).unwrap();
        assert_eq!(cleaned[0].body, "First point.\n\nNext point.");
        assert!(apply_cleanup(edits.clone(), output(vec![1, 2])).is_err());
        assert!(apply_cleanup(edits.clone(), output(vec![1, 0])).is_err());
        assert!(apply_cleanup(edits, output(vec![0])).is_err());
        let (mode, _) = cleanup_units("First point.\n\nNext: [details](https://example.test)");
        assert!(matches!(mode, CleanupMode::Frozen));
        let (base_url, observed) =
            crate::workflow_foundation::structured_output::test_server::serve(
                json!({"sections":[{"id":"task","order":[0,1]}]}),
                200,
            )
            .await;
        settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base_url,"model":"fixture","api_key":"fixture"}),
        )
        .unwrap();
        let preview = preview_cleanup(&app, input).await;
        assert_eq!(preview.status, 200, "{}", preview.body);
        assert_eq!(
            preview.body["sections"][0]["body"],
            "First point.\n\nNext point."
        );
        assert!(preview.body["previewHash"].as_str().is_some());
        let sent = observed.await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(sent["messages"][1]["content"].as_str().unwrap())
                .unwrap(),
            outbound
        );
        assert_eq!(
            sent["messages"][0]["content"].as_str().unwrap().trim(),
            agents::operation_prompt("report_cleanup").unwrap().trim(),
        );
        assert!(!sent.to_string().contains("DELETED_MARKER"));
        assert!(!sent.to_string().contains("GENERATION_MARKER"));
        let cleanup_id: String = connection
            .query_row(
                "SELECT id FROM ai_jobs_v2 WHERE task_kind='report_cleanup' AND entity_id=?",
                [&report_id],
                |r| r.get(0),
            )
            .unwrap();
        let job = jobs::get(&app.db_path, &cleanup_id).unwrap();
        assert_eq!(job["entity_type"], "report");
        assert_eq!(job["entity_id"], report_id);
        assert_eq!(job["origin"]["reportId"], report_id);
        assert!(job["origin"].get("taskId").is_none());
        assert_eq!(job["status"], "completed");
        assert_eq!(job["calls_completed"], 1);
        assert_eq!(
            status(&connection, &app.vault, &report_id).unwrap()["markdown"],
            original["markdown"]
        );
        assert!(super::super::foreground_jobs::Tracking::start(
            &app.db_path,
            &app.jobs,
            "report_cleanup",
            "model",
            json!({"reportId":Uuid::new_v4()})
        )
        .is_err());
    }

    fn provider(
        settings_path: &Path,
        heading: &'static str,
        source_title: &'static str,
        send_heading: bool,
        approve_heading: bool,
        historical: bool,
    ) -> std::thread::JoinHandle<Value> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        settings::save_provider(settings_path,&json!({"base_url":format!("http://127.0.0.1:{port}/v1"),"model":"fixture","api_key":"fixture"})).unwrap();
        std::thread::spawn(move || {
            let mut observed = Value::Null;
            let mut index = 0;
            let mut scanned_bytes = 0;
            while index < 5 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(8)))
                    .unwrap();
                let mut reader = std::io::BufReader::new(&mut stream);
                let mut size = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header == "\r\n" || header.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            size = value.trim().parse().unwrap();
                        }
                    }
                }
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                let input: Value =
                    serde_json::from_str(request["messages"][1]["content"].as_str().unwrap())
                        .unwrap();
                let fragment = input["fragment"].as_str();
                let declared_agent = if fragment.is_some() {
                    "report_compression"
                } else {
                    match index {
                        0 | 2 => "report_writer",
                        1 => "report_verifier",
                        3 => "report_extra_selector",
                        _ => "report_polish",
                    }
                };
                assert_eq!(request["response_format"]["type"], "json_object");
                assert_eq!(
                    request["messages"][0]["content"].as_str().unwrap().trim(),
                    agents::operation_prompt(declared_agent).unwrap().trim(),
                );
                let output = if let Some(fragment) = fragment {
                    scanned_bytes += fragment.len();
                    if fragment.contains("Verified 12 migrations in paleorchid251") {
                        json!({"passages":[{"quote":"Verified 12 migrations in paleorchid251","rank":3}]})
                    } else {
                        json!({"passages":[]})
                    }
                } else if index == 1 {
                    assert!(input["claims"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|c| c["id"] == "unsupported"));
                    if send_heading {
                        assert_eq!(
                            input["headings"],
                            json!([{
                                "blockId":"test","taskId":"choose","sourceTitle":source_title,"heading":heading
                            }])
                        );
                    } else {
                        assert_eq!(input["headings"], json!([]));
                    }
                    // Even fabricated approval IDs cannot add a title.
                    if approve_heading {
                        json!({"confirmedClaimIds":["known","recorded"],"confirmedHeadingBlockIds":["test","summary","missing"]})
                    } else {
                        // Older provider response shape; the draft title is not approved.
                        json!({"confirmedClaimIds":["known","recorded"]})
                    }
                } else if index == 0 {
                    let evidence = input["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|s| s["kind"] == "work_log")
                        .unwrap();
                    let recorded = input["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|source| source["kind"] == "completion_report")
                        .unwrap();
                    assert!(evidence["text"]
                        .as_str()
                        .unwrap()
                        .starts_with("Verified 12 migrations in paleorchid251"));
                    assert!(recorded["text"]
                        .as_str()
                        .unwrap()
                        .starts_with("Recorded handover with the service team"));
                    assert_eq!(evidence["inPeriod"], !historical);
                    assert_eq!(recorded["inPeriod"], !historical);
                    assert_eq!(
                        recorded["historicalOutcome"].as_bool().unwrap_or(false),
                        historical
                    );
                    assert!(input["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|source| source["kind"] != "task_activity"));
                    json!({"sections":[
                {"blockId":"test","heading":heading,"claims":[
                    {"id":"known","status":"confirmed","kind":"fact","text":"Verified 12 migrations in paleorchid251.","sourceId":evidence["id"],"quote":"Verified 12 migrations in paleorchid251"},
                    {"id":"recorded","status":"confirmed","kind":"fact","text":"Recorded handover with the service team.","sourceId":recorded["id"],"quote":"Recorded handover with the service team"},
                    {"id":"unknown","status":"omitted","kind":"fact","text":"Unverified 99 migrations.","sourceId":evidence["id"],"quote":""},
                    {"id":"unsupported","status":"confirmed","kind":"fact","text":"Verified 12 rollbacks.","sourceId":evidence["id"],"quote":"Verified 12 migrations in paleorchid251"}]},
                {"blockId":"off-layout","private":"PRIVATE_UNREVIEWED"}]})
                } else if index == 2 {
                    assert_eq!(input["blocks"][0]["id"], "failed");
                    assert!(input["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|s| s["taskId"] != "choose"));
                    json!({"malformed":"PRIVATE_UNREVIEWED"})
                } else if index == 3 {
                    assert_eq!(input["blockId"], "summary");
                    assert!(input.get("sources").is_none());
                    assert!(!input.to_string().contains("rollbacks"));
                    assert_eq!(input["approvedClaims"].as_array().unwrap().len(), 2);
                    json!({"claimIds":[input["approvedClaims"][0]["id"],"unknown"]})
                } else {
                    assert!(input.get("sources").is_none());
                    assert!(!input.to_string().contains("rollbacks"));
                    assert_eq!(input["sections"].as_array().unwrap().len(), 2);
                    if input["locale"] == "ko" {
                        // A model cannot target the generated TOC, even with a permitted phrase.
                        json!({"transitions":[{"blockId":"summary","style":"overview"},{"blockId":"contents","style":"details"}]})
                    } else {
                        json!({"transitions":[{"blockId":"summary","style":"overview"},{"blockId":"test","style":"details"}]})
                    }
                };
                let response =
                    json!({"choices":[{"message":{"content":output.to_string()}}]}).to_string();
                write!(stream,"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",response.len(),response).unwrap();
                if fragment.is_none() {
                    if index == 0 {
                        observed = input;
                    }
                    index += 1;
                }
            }
            assert_eq!(scanned_bytes >= compression::MIN_BYTES, historical);
            observed
        })
    }

    #[tokio::test]
    async fn declared_task_workflow_omits_verifier_when_no_claim_is_eligible() {
        let (_root, app) = fixture();
        let request: Request = serde_json::from_value(projected_request("task")).unwrap();
        let source = Source {
            id: "s1".into(),
            task_id: "task".into(),
            title: "Task".into(),
            kind: SourceKind::Specification,
            historical_outcome: false,
            activity: None,
            compression_budget: None,
            locator: "fixture".into(),
            event_date: None,
            in_period: false,
            text: "Plan the migration.".into(),
        };
        // Only one provider response exists. A verifier call would fail.
        let (base_url, observed) =
            crate::workflow_foundation::structured_output::test_server::serve(
                json!({"sections":[{"blockId":"task","claims":[],"claimIds":[]}]}),
                200,
            )
            .await;
        settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base_url,"model":"fixture","api_key":"fixture"}),
        )
        .unwrap();
        let (_, notes) = execute_report_task(
            &app.settings_path,
            &request,
            &[source],
            &CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(notes.len(), 1);
        let sent = observed.await.unwrap();
        assert_eq!(sent["response_format"]["type"], "json_object");
        assert_eq!(
            sent["messages"][0]["content"].as_str().unwrap().trim(),
            agents::operation_prompt("report_writer").unwrap().trim(),
        );
        assert!(sent["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("exact continuous verbatim supporting source text"));
    }

    #[tokio::test]
    async fn nullable_verifier_withholds_claims_in_native_report_generation() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn, "choose", "in_progress");
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('fixture','choose','Verified 12 migrations.','2025-10-01')", []).unwrap();
        let input = projected_request("choose");
        let request: Request = serde_json::from_value(input.clone()).unwrap();
        let sources = WikiEvidenceCollector
            .collect(&conn, &request, 65_536)
            .unwrap();
        let source = sources
            .iter()
            .find(|s| s.kind == SourceKind::WorkLog)
            .unwrap();
        settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":"lean_report"}))
            .unwrap();
        // Only the writer may call the provider. The draft can pass local
        // quote checking, even when its actual assertion is false.
        let claim = |id: &str, text: &str| json!({"id":id,"status":"confirmed","kind":"fact","text":text,"sourceId":source.id,"quote":"Verified 12 migrations."});
        let (base_url, observed) = crate::workflow_foundation::structured_output::test_server::serve(
            json!({"sections":[{"blockId":"task","heading":"Migration", "claimIds":[],"claims":[claim("supported","Verified 12 migrations."),claim("false","Verified 12 rollbacks.")]}]}),
            200,
        ).await;
        settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base_url,"model":"fixture","api_key":"fixture"}),
        )
        .unwrap();
        let id = input["operationId"].as_str().unwrap().to_owned();
        let response = app
            .execute_workflow(super::super::NativeOperation {
                name: "report.generate".into(),
                input,
            })
            .await;
        assert_eq!(response.status, 200, "{}", response.body);
        let report = wait_for(&app, &id, "no_reportable_content").await;
        assert_eq!(report["evidence"], json!([]));
        assert!(report["markdown"].is_null());
        assert!(report["reviewNotes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["code"] == "verifier_disabled"));
        let sent = observed.await.unwrap();
        assert_eq!(
            sent["messages"][0]["content"].as_str().unwrap().trim(),
            agents::operation_prompt("report_writer").unwrap().trim()
        );
    }

    #[tokio::test]
    async fn writer_grounded_report_keeps_sources_without_claiming_independent_review() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn, "choose", "in_progress");
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('fixture','choose','Recorded 12 migrations. Supplier proposed $35 discount, not confirmed. Purchasing remains blocked pending written approval.','2025-10-01')", []).unwrap();
        let input = projected_request("choose");
        let request: Request = serde_json::from_value(input.clone()).unwrap();
        let sources = WikiEvidenceCollector.collect(&conn, &request, 65_536).unwrap();
        let source = sources.iter().find(|s| s.kind == SourceKind::WorkLog).unwrap();
        settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":"latency"})).unwrap();
        let claim = |id: &str, status: &str, quote: &str| json!({
            "id":id,"status":status,"kind":"fact","text":quote,"sourceId":source.id,"quote":quote
        });
        // One writer response only. Invalid/missing quotations and fabricated
        // native-only provenance cannot pass structural screening.
        let (base_url, observed) = crate::workflow_foundation::structured_output::test_server::serve(
            json!({"sections":[{"blockId":"task","heading":"Invented heading","claimIds":[],"claims":[
                claim("supported","confirmed","Recorded 12 migrations."),
                claim("pending-discount","confirmed","Supplier proposed $35 discount, not confirmed."),
                claim("approval-gate","confirmed","Purchasing remains blocked pending written approval."),
                json!({"id":"wrong-number","status":"confirmed","kind":"fact","text":"Supplier proposed $36 discount.","sourceId":source.id,"quote":"Supplier proposed $35 discount, not confirmed."}),
                claim("unsupported","confirmed","Invented 99 migrations."),
                claim("raw-native","writer_grounded","Recorded 12 migrations.")
            ]}]}),
            200,
        ).await;
        settings::save_provider(&app.settings_path, &json!({"base_url":base_url,"model":"fixture","api_key":"fixture"})).unwrap();
        let id = input["operationId"].as_str().unwrap().to_owned();
        let response = app.execute_workflow(super::super::NativeOperation{name:"report.generate".into(),input}).await;
        assert_eq!(response.status,200,"{}",response.body);
        let report = wait_for(&app, &id, "saved").await;
        let evidence = report["evidence"].as_array().unwrap();
        assert_eq!(evidence.len(), 3);
        assert!(evidence.iter().all(|row| row["verificationMode"] == "writer_grounded"));
        let md = report["markdown"].as_str().unwrap();
        assert!(md.contains("Recorded 12 migrations."));
        assert!(md.contains("Supplier proposed $35 discount, not confirmed."));
        assert!(md.contains("Purchasing remains blocked pending written approval."));
        assert!(!md.contains("$36"));
        assert!(!md.contains("Invented"));
        let notes = report["reviewNotes"].as_array().unwrap();
        assert!(notes.iter().any(|note| note["code"]=="writer_grounded_report"));
        assert!(notes.iter().any(|note| note["code"]=="polish_disabled"));
        let sent = observed.await.unwrap();
        assert_eq!(sent["messages"][0]["content"].as_str().unwrap().trim(),
            agents::operation_prompt("report_writer_grounded").unwrap().trim());
    }

    #[tokio::test]
    async fn batch_report_writes_tasks_and_scoped_extra_in_one_call() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn, "venue", "in_progress");
        task_fixture(&conn, "print", "in_progress");
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('venue-log','venue','Do not order or pay until written Finance approval.','2025-10-01'),('print-log','print','Printed 12 notices.','2025-10-01')", []).unwrap();
        let mut input = projected_request("venue");
        input["locale"] = json!("en");
        input["blocks"] = json!([
            {"type":"task","id":"venue-block","taskId":"venue","intent":"report","emphasis":""},
            {"type":"extra","id":"venue-summary","title":"Decisions","instruction":"Include blockers only","taskIds":["venue"]},
            {"type":"task","id":"print-block","taskId":"print","intent":"report","emphasis":""}
        ]);
        let request: Request = serde_json::from_value(input.clone()).unwrap();
        let sources = WikiEvidenceCollector.collect(&conn, &request, 65_536).unwrap();
        let venue = sources.iter().find(|s| s.kind == SourceKind::WorkLog && s.task_id == "venue").unwrap();
        let print = sources.iter().find(|s| s.kind == SourceKind::WorkLog && s.task_id == "print").unwrap();
        settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":"latency_batch"})).unwrap();
        let (base_url, observed) = crate::workflow_foundation::structured_output::test_server::serve(json!({"sections":[
            {"blockId":"venue-block","claims":[{"id":"gate","status":"confirmed","kind":"fact","text":venue.text,"quote":venue.text,"sourceId":venue.id}],"claimIds":[]},
            {"blockId":"venue-summary","claims":[],"claimIds":["gate","print-count"]},
            {"blockId":"print-block","claims":[{"id":"print-count","status":"confirmed","kind":"fact","text":print.text,"quote":print.text,"sourceId":print.id}],"claimIds":[]}
        ]}),200).await;
        settings::save_provider(&app.settings_path,&json!({"base_url":base_url,"model":"fixture","api_key":"fixture"})).unwrap();
        let id = input["operationId"].as_str().unwrap().to_owned();
        let response = app.execute_workflow(super::super::NativeOperation{name:"report.generate".into(),input}).await;
        assert_eq!(response.status,200,"{}",response.body);
        let report = wait_for(&app,&id,"saved").await;
        assert_eq!(report["evidence"].as_array().unwrap().len(),2);
        let sections = report["sections"].as_array().unwrap();
        let summary = sections.iter().find(|x| x["id"] == "venue-summary").unwrap()["body"].as_str().unwrap();
        assert!(summary.contains("Do not order or pay until written Finance approval."));
        assert!(!summary.contains("Printed 12 notices."));
        assert!(report["reviewNotes"].as_array().unwrap().iter().any(|x| x["code"]=="batch_report"));
        assert!(report["evidence"].as_array().unwrap().iter().all(|x| x["verificationMode"] == "writer_grounded"));
        let sent = observed.await.unwrap();
        assert_eq!(sent["messages"][0]["content"].as_str().unwrap().trim(),agents::operation_prompt("report_writer_batch_grounded").unwrap().trim());
        let context:Value = serde_json::from_str(sent["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(context["blocks"].as_array().unwrap().len(),3);
    }

    async fn batch_sequence_provider(settings_path: &Path, responses: Vec<Value>) -> tokio::task::JoinHandle<Vec<Value>> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        settings::save_provider(settings_path,&json!({"base_url":format!("http://{}",listener.local_addr().unwrap()),"model":"fixture","api_key":"fixture"})).unwrap();
        tokio::spawn(async move {
            let mut requests = Vec::new();
            for response in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let mut buf = [0u8;4096];
                let (end,len) = loop {
                    let n = socket.read(&mut buf).await.unwrap(); assert!(n > 0); bytes.extend_from_slice(&buf[..n]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let len = String::from_utf8_lossy(&bytes[..end]).lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|v|v.trim().parse::<usize>().unwrap())).unwrap();
                        if bytes.len() >= end+4+len {break (end,len);}
                    }
                };
                requests.push(serde_json::from_slice(&bytes[end+4..end+4+len]).unwrap());
                let body = json!({"choices":[{"message":{"content":response.to_string()}}]}).to_string();
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).as_bytes()).await.unwrap();
            }
            requests
        })
    }

    #[tokio::test]
    async fn batch_report_missing_required_scope_falls_back_once() {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        task_fixture(&conn,"venue","in_progress");
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('venue-log','venue','Recorded written approval requirement.','2025-10-01')", []).unwrap();
        let mut input = projected_request("venue"); input["locale"] = json!("en");
        let request:Request=serde_json::from_value(input.clone()).unwrap();
        let sources=WikiEvidenceCollector.collect(&conn,&request,65_536).unwrap();
        let source=sources.iter().find(|x|x.kind==SourceKind::WorkLog).unwrap();
        settings::save_agent_profile(&app.settings_path,&json!({"agentProfile":"latency_batch"})).unwrap();
        let server=batch_sequence_provider(&app.settings_path,vec![json!({"sections":[]}),json!({"sections":[{"blockId":"task","claims":[{"id":"x","status":"confirmed","kind":"fact","text":source.text,"quote":source.text,"sourceId":source.id}],"claimIds":[]} ]})]).await;
        let id=input["operationId"].as_str().unwrap().to_owned();
        let response=app.execute_workflow(super::super::NativeOperation{name:"report.generate".into(),input}).await;
        assert_eq!(response.status,200,"{}",response.body);
        let report=wait_for(&app,&id,"saved").await;
        assert!(report["markdown"].as_str().unwrap().contains("Recorded written approval requirement."));
        let notes=report["reviewNotes"].as_array().unwrap();
        assert!(notes.iter().any(|x|x["code"]=="batch_report_fallback"));
        assert!(!notes.iter().any(|x|x["code"]=="batch_report"));
        let requests=tokio::time::timeout(std::time::Duration::from_secs(3),server).await.expect("fallback request not received").unwrap();
        assert_eq!(requests.len(),2);
    }

    #[tokio::test]
    async fn compact_batch_restores_canonical_quote_and_proposals_in_one_call() {
        let (_root, app)=fixture(); let conn=database::open(&app.db_path).unwrap();
        task_fixture(&conn,"venue","in_progress");
        let quote="Do not order or pay until written approval.";
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('venue-log','venue',?1,'2025-10-01')",[quote]).unwrap();
        let mut input=projected_request("venue"); input["locale"]=json!("en");
        input["blocks"].as_array_mut().unwrap().push(json!({"type":"extra","id":"summary","title":"Decisions","instruction":"Include blockers","taskIds":["venue"]}));
        let request:Request=serde_json::from_value(input.clone()).unwrap();
        let sources=WikiEvidenceCollector.collect(&conn,&request,65_536).unwrap();
        let catalog=compact_quotes::Catalog::new(&request,&sources).unwrap().wire();
        let source=sources.iter().find(|x|x.kind==SourceKind::WorkLog).unwrap();
        let alias=catalog["quotationCatalog"].as_array().unwrap().iter().find(|x|x["sourceId"]==source.id && x["quote"]==quote).unwrap()["q"].clone();
        settings::save_agent_profile(&app.settings_path,&json!({"agentProfile":"latency_compact_report"})).unwrap();
        let (url, observed)=crate::workflow_foundation::structured_output::test_server::serve(json!({"sections":[
            {"blockId":"task","claims":[{"q":alias,"k":"fact","t":quote}],"claimIds":[]},
            {"blockId":"summary","claims":[],"claimIds":["t1-c0"]}]}),200).await;
        settings::save_provider(&app.settings_path,&json!({"base_url":url,"model":"fixture","api_key":"fixture"})).unwrap();
        let id=input["operationId"].as_str().unwrap().to_owned();
        let response=app.execute_workflow(super::super::NativeOperation{name:"report.generate".into(),input}).await;
        assert_eq!(response.status,200,"{}",response.body);
        let report=wait_for(&app,&id,"saved").await;
        assert_eq!(report["evidence"].as_array().unwrap().len(),1);
        assert_eq!(report["evidence"][0]["quote"],quote);
        assert_eq!(report["evidence"][0]["locator"],source.locator);
        assert_eq!(report["evidence"][0]["verificationMode"],"writer_grounded");
        assert_eq!(report["markdown"].as_str().unwrap().matches(quote).count(),2);
        assert!(report["reviewNotes"].as_array().unwrap().iter().any(|x|x["code"]=="compact_quote_report"));
        let sent=observed.await.unwrap();
        let context:Value=serde_json::from_str(sent["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(context["taskAddress"]["task"],"t1-c");
        assert!(context["quotationCatalog"].as_array().unwrap().iter().any(|x|x["q"]==alias));
    }

    #[tokio::test]
    async fn compact_batch_unknown_quote_falls_back_to_canonical_writer_once() {
        let (_root,app)=fixture(); let conn=database::open(&app.db_path).unwrap();
        task_fixture(&conn,"venue","in_progress");
        let quote="Recorded written approval requirement.";
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('venue-log','venue',?1,'2025-10-01')",[quote]).unwrap();
        let mut input=projected_request("venue"); input["locale"]=json!("en");
        let request:Request=serde_json::from_value(input.clone()).unwrap();
        let sources=WikiEvidenceCollector.collect(&conn,&request,65_536).unwrap();
        let source=sources.iter().find(|s|s.kind==SourceKind::WorkLog).unwrap();
        settings::save_agent_profile(&app.settings_path,&json!({"agentProfile":"latency_compact_report"})).unwrap();
        let server=batch_sequence_provider(&app.settings_path,vec![
            json!({"sections":[{"blockId":"task","claims":[{"q":"Q999999","k":"fact","t":quote}],"claimIds":[]}]}),
            json!({"sections":[{"blockId":"task","claims":[{"id":"gate","status":"confirmed","kind":"fact","text":quote,"quote":quote,"sourceId":source.id}],"claimIds":[]}]})]).await;
        let id=input["operationId"].as_str().unwrap().to_owned();
        let response=app.execute_workflow(super::super::NativeOperation{name:"report.generate".into(),input}).await;
        assert_eq!(response.status,200,"{}",response.body);
        let report=wait_for(&app,&id,"saved").await;
        assert!(report["markdown"].as_str().unwrap().contains(quote));
        assert!(report["reviewNotes"].as_array().unwrap().iter().any(|x|x["code"]=="batch_report_fallback"));
        let requests=tokio::time::timeout(std::time::Duration::from_secs(3),server).await.expect("fallback request not received").unwrap();
        assert_eq!(requests.len(),2);
        let first:Value=serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
        let second:Value=serde_json::from_str(requests[1]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(first["quotationCatalog"].is_array()); assert!(second.get("quotationCatalog").is_none());
    }

    #[tokio::test]
    async fn nullable_polish_returns_typed_noop_without_provider_configuration() {
        let (_root, app) = fixture();
        let graph = Workflow::parse_for(
            "id: optional\ntype: workflow\ncontract: report_generation\ncontract_version: 1\nversion: 1\nsteps:\n  - id: polish\n    operation: report_polish\n    agent: null\n  - id: extras\n    operation: report_extra_selector\n    agent: null",
            &[], &[],
        ).unwrap();
        let token = CancellationToken::new();
        let polish: Polish = model_step_json(
            &app.settings_path,
            &graph.steps()[0],
            "report_polish",
            ResponseStage::Draft,
            json!({}),
            &token,
        )
        .await
        .unwrap();
        assert!(polish.transitions.is_empty());
        let extras: ExtraSelection = model_step_json(
            &app.settings_path,
            &graph.steps()[1],
            "report_extra_selector",
            ResponseStage::Draft,
            json!({}),
            &token,
        )
        .await
        .unwrap();
        assert!(extras.claim_ids.is_empty());
        token.cancel();
        assert!(model_step_json::<Polish>(
            &app.settings_path,
            &graph.steps()[0],
            "report_polish",
            ResponseStage::Draft,
            json!({}),
            &token
        )
        .await
        .is_err());
    }

    #[tokio::test]
    async fn desktop_workflow_saves_supported_report_and_keeps_it_out_of_general_search() {
        report_heading_workflow(
            "en",
            "12건 마이그레이션",
            "12 migrations",
            true,
            true,
            "12 migrations",
            false,
        )
        .await;
    }

    #[tokio::test]
    async fn desktop_workflow_localizes_korean_task_headings_and_rejects_numeric_drift() {
        report_heading_workflow(
            "ko",
            "12 migrations",
            "마이그레이션 12건",
            true,
            true,
            "마이그레이션 12건",
            false,
        )
        .await;
        report_heading_workflow(
            "ko",
            "12 migrations",
            "마이그레이션 13건",
            false,
            true,
            "태스크 1",
            false,
        )
        .await;
        report_heading_workflow(
            "ko",
            "12 migrations",
            "롤백 12건 완료",
            true,
            false,
            "태스크 1",
            false,
        )
        .await;
    }

    #[tokio::test]
    async fn desktop_workflow_compresses_log_and_saves_dated_results_and_no_change_line() {
        report_heading_workflow(
            "en",
            "12 migrations",
            "12 migrations",
            true,
            true,
            "12 migrations",
            true,
        )
        .await;
    }

    async fn report_heading_workflow(
        locale: &str,
        source_title: &'static str,
        heading: &'static str,
        send_heading: bool,
        approve_heading: bool,
        expected: &str,
        historical: bool,
    ) {
        let (_root, app) = fixture();
        let conn = database::open(&app.db_path).unwrap();
        let day = chrono::Local::now().date_naive().to_string();
        let source_day = if historical {
            "2025-10-01"
        } else {
            day.as_str()
        };
        for task in ["choose", "not-selected"] {
            let (state, stamp) = if historical && task == "choose" {
                ("completed", source_day)
            } else {
                ("in_progress", day.as_str())
            };
            conn.execute(
                "INSERT INTO tasks(id,state,created_at,last_user_activity_at) VALUES(?,?,?,?)",
                params![task, state, stamp, stamp],
            )
            .unwrap();
            conn.execute("INSERT INTO task_revisions(task_id,revision,title,detail,content_hash,created_at) VALUES(?,1,?,'Run migration validation','hash',?)",params![task,source_title,stamp]).unwrap();
            conn.execute(
                "INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?,?,?,?)",
                params![
                    task,
                    task,
                    if historical && task == "choose" {
                        format!(
                            "{}\nVerified 12 migrations in paleorchid251",
                            "Routine fixture work note. ".repeat(40_000)
                        )
                    } else {
                        format!(
                            "Verified 12 migrations in paleorchid251 {}",
                            "가".repeat(1_000)
                        )
                    },
                    stamp
                ],
            )
            .unwrap();
        }
        assert_eq!(
            execute(&app, "report.taskCandidates", json!({})).body["tasks"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        conn.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at)
            VALUES('fixture-completion','choose',1,'',?2,'fixture-operation',?1)",
            params![source_day, format!("Recorded handover with the service team {}", "나".repeat(1_000))]).unwrap();
        let other: String = conn
            .query_row("SELECT id FROM tasks WHERE id!='choose'", [], |row| {
                row.get(0)
            })
            .unwrap();
        let fake = provider(
            &app.settings_path,
            heading,
            source_title,
            send_heading,
            approve_heading,
            historical,
        );
        let id = Uuid::new_v4().to_string();
        let request = json!({"operationId":id,"audience":"Lead","tone":"Brief","locale":locale,"startDate":day,"endDate":day,"blocks":[
            {"type":"toc","id":"contents","title":"Contents","instruction":"numbered list"},
            {"type":"extra","id":"summary","title":"Top line","instruction":"Pick one claim","taskIds":["choose"]},
            {"type":"task","id":"test","taskId":"choose","intent":"report","emphasis":""},
            {"type":"task","id":"failed","taskId":other,"intent":"report","emphasis":""}]});
        let dispatch = |input| {
            app.execute_workflow(super::super::NativeOperation {
                name: "report.generate".into(),
                input,
            })
        };
        assert_eq!(dispatch(request.clone()).await.status, 200);
        assert_eq!(dispatch(request).await.status, 200);
        let saved = wait_for(&app, &id, "saved").await;
        let supplied = fake.join().unwrap();
        assert!(supplied["sources"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["taskId"] == "choose"));
        assert_eq!(supplied["blocks"].as_array().unwrap().len(), 1);
        assert!(!supplied.to_string().contains("numbered list"));
        let md = saved["markdown"].as_str().unwrap();
        assert!(md.contains("1. [Top line](#top-line)"), "{md}");
        assert!(
            md.lines().any(|line| line == format!("## {expected}")),
            "{md}"
        );
        assert!(!md.contains("Never render this"));
        assert_eq!(saved["evidence"][0]["sourceTitle"], source_title);
        assert!(md.contains("Verified 12 migrations"));
        assert!(md.contains("Recorded handover with the service team"));
        if historical {
            assert!(md.contains("Outside reporting period (2025-10-01): Recorded handover"));
            assert!(md.contains("Outside reporting period (2025-10-01): Verified 12 migrations"));
            assert!(!md.contains("Routine fixture work note"));
            assert!(saved["evidence"].as_array().unwrap().iter().any(|e| {
                e["locator"] == "work_log:choose"
                    && e["quote"] == "Verified 12 migrations in paleorchid251"
            }));
            assert!(md.contains(&format!("Last recorded activity: {source_day}. No subsequent changes recorded through {day}.")));
        } else {
            assert!(!md.contains("No subsequent changes recorded"));
        }
        assert!(saved["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["locator"] == "completion:fixture-completion:report"));
        assert!(!md.contains("99 migrations"));
        assert!(!md.contains("rollbacks"));
        assert!(!md.contains("unsupported_content_omitted"));
        assert!(!md.contains("PRIVATE_UNREVIEWED"));
        assert!(!md.contains("unknown_section_omitted"));
        assert!(saved["reviewNotes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["code"] == "unknown_section_omitted"));
        assert!(saved["reviewNotes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["blockId"] == "failed" && note["code"] == "task_draft_failed"));
        assert!(!md.contains("task_draft_failed"));
        let notes = saved["reviewNotes"].as_array().unwrap();
        assert!(notes
            .iter()
            .any(|n| n["blockId"] == "summary" && n["code"] == "unsupported_content_omitted"));
        if locale == "ko" {
            assert!(notes.iter().any(|n| n["code"] == "polish_skipped"));
            assert!(!md.contains("먼저 아래 내용을 정리했습니다."));
            assert!(!md.contains("이어서 태스크별 내용을 살펴봅니다."));
        } else {
            assert!(md.contains("Next, the task-level details."));
        }
        let relative = saved["relativePath"].as_str().unwrap();
        let stem = super::super::document_filename::dated_stem(
            saved["title"].as_str().unwrap(),
            "Report",
            chrono::Local::now().date_naive(),
        );
        assert_eq!(relative, format!("Reports/Drafts/{stem}.md"));
        assert!(md.contains(&format!("report_id: {id}")));
        let moved = app.vault.join("Moved.md");
        std::fs::copy(
            app.vault.join(saved["relativePath"].as_str().unwrap()),
            &moved,
        )
        .unwrap();
        std::fs::write(
            app.vault.join("Ordinary.md"),
            "# Ordinary\n\nnormalmarker251",
        )
        .unwrap();
        super::super::vault::index(&app.db_path, &app.vault, &app.semantic, false, false).unwrap();
        for (query, total) in [("paleorchid251", 0), ("normalmarker251", 1)] {
            assert_eq!(
                super::super::vault::search(&app.db_path, &app.semantic, query, 9, 0, false)
                    .unwrap()["results"]
                    .as_array()
                    .unwrap()
                    .len(),
                total
            );
        }
        assert_eq!(
            conn.query_row("SELECT count(*) FROM task_work_log_entries", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            conn.query_row(
                "SELECT count(*) FROM ai_jobs_v2 WHERE task_kind='report_writing'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
}

/// Seed a previously saved synthetic report without calling the model, so the
/// benchmark measures only the user's cleanup preview action.
#[cfg(test)]
pub(super) fn bench_seed_cleanup_report(
    app: &NativeApplication,
    sections: &Value,
    locale: &str,
) -> Result<Value, String> {
    let id = Uuid::new_v4().to_string();
    let blocks = sections.as_array().ok_or("invalid_fixture")?.iter().map(|section| {
        if section["type"] == "task" {
            json!({"type":"task","id":section["id"],"taskId":"fixture-venue","intent":"report","emphasis":""})
        } else {
            json!({"type":"extra","id":section["id"],"title":section["title"],"instruction":"","taskIds":[]})
        }
    }).collect::<Vec<_>>();
    let request: Request = serde_json::from_value(json!({"operationId":id,
        "audience":"Venue committee","tone":"Brief","locale":locale,"periodMode":"custom",
        "startDate":"2026-09-24","endDate":"2026-09-30","blocks":blocks}))
    .map_err(err)?;
    let sections = sections.as_array().ok_or("invalid_fixture")?.iter().map(|section|
        json!({"id":section["id"],"title":section["title"],"body":section["markdown"],"toc":false})
    ).collect::<Vec<_>>();
    let candidate: Candidate = serde_json::from_value(json!({"title":"Venue comparison",
        "sections":sections,"reviewNotes":[],"evidence":[]}))
    .map_err(err)?;
    let markdown = report::render(&request, &id, &candidate.title, &candidate.sections);
    let connection = database::open(&app.db_path)?;
    connection.execute("INSERT INTO desktop_reports(id,vault_key,request_json,sources_json,audience,title,stage,candidate_json,markdown) VALUES(?,?,?,'[]','Venue committee','Venue comparison','save_pending',?,?)",
        params![id,vault_key(&app.vault)?,serde_json::to_string(&request).map_err(err)?,serde_json::to_string(&candidate).map_err(err)?,markdown]).map_err(err)?;
    connection.execute("INSERT INTO ai_jobs_v2(id,task_kind,entity_type,entity_id,status,result_interface,worker_id) VALUES(?1,?2,'report',?1,'running','report_writer','bench-worker')",
        params![id,report::KIND]).map_err(err)?;
    save(
        &app.db_path,
        &app.vault,
        &app.semantic,
        &id,
        Some("bench-worker"),
    )?;
    status(&connection, &app.vault, &id)
}

/// Inspect the exact production evidence collector output for a synthetic report
/// request without contacting a model or altering its sources.
#[cfg(test)]
pub(super) fn bench_collect_report_sources(
    app: &NativeApplication,
    request: &Value,
) -> Result<Value, String> {
    let request: Request = serde_json::from_value(request.clone()).map_err(err)?;
    request.validate()?;
    let connection = database::open(&app.db_path)?;
    let sources = WikiEvidenceCollector.collect(
        &connection,
        &request,
        settings::context_size_bytes(&app.settings_path)?,
    )?;
    Ok(json!(sources))
}
