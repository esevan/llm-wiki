use super::{date, err, ELIGIBLE_TASKS};
use crate::domain::report::{Block, Request, Source, SourceKind, TaskActivity};
use rusqlite::{params, Connection, OptionalExtension};

pub(super) trait EvidenceCollector {
    fn collect(
        &self,
        connection: &Connection,
        request: &Request,
        context_budget: usize,
    ) -> Result<Vec<Source>, String>;
}

pub(super) struct WikiEvidenceCollector;

impl EvidenceCollector for WikiEvidenceCollector {
    fn collect(
        &self,
        connection: &Connection,
        request: &Request,
        context_budget: usize,
    ) -> Result<Vec<Source>, String> {
        let selected = request
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Task { task_id, .. } => Some(task_id),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut sources = vec![];
        let total = context_budget.saturating_sub(12_000).min(45_000);
        let per = (total / selected.len().max(1) / 2).min(5_200);
        if per < 400 {
            return Err("context_limit".into());
        }
        for task in selected {
            let (revision,title,specification,non_goals,updated,state): (i64,String,String,String,String,String)=connection.query_row(
            &format!("{ELIGIBLE_TASKS} SELECT revision,title,detail||char(10)||outcome||char(10)||scope||char(10)||validation_criteria,non_goals,created_at,report_state FROM report_tasks WHERE id=?"),
            [task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))
        ).optional().map_err(err)?.ok_or_else(|| format!("missing_task:{task}"))?;
            // `per` is already half of the context budget apportioned to this
            // task. Reserve a small additional, bounded slice from its unused
            // half for explicit non-goals, without shrinking primary or existing
            // specification/Knowledge allowances. The provider-size guard stays.
            let non_goal_budget = non_goals.trim().len().min(per / 10);
            let mut left = per.saturating_add(non_goal_budget);
            let start = sources.len();
            let mut push = |kind, locator: String, when: &str, text: &str, budget: usize| {
                let text = text.trim();
                if text.is_empty() || left == 0 {
                    return;
                }
                let mut len = budget.min(left).min(text.len());
                while !text.is_char_boundary(len) {
                    len -= 1;
                }
                if len == 0 {
                    return;
                }
                let compress = text.len() >= super::compression::MIN_BYTES
                    && matches!(
                        kind,
                        SourceKind::WorkLog
                            | SourceKind::CompletionReport
                            | SourceKind::CompletionEvidence
                            | SourceKind::RunFinalReport
                    );
                // A long Markdown line or an unpunctuated Korean note is still
                // evidence. Prefer a nearby boundary, but never discard the excerpt
                // just because there is no full sentence in its byte allowance.
                let end = if len < text.len() && !compress {
                    text[..len]
                        .char_indices()
                        .rev()
                        .find(|(i, ch)| {
                            *i >= len / 2
                                && matches!(ch, '\n' | '.' | '!' | '?' | '。' | '！' | '？')
                        })
                        .map_or(len, |(i, ch)| i + ch.len_utf8())
                } else {
                    len
                };
                left -= end;
                let when = date(when);
                let in_period =
                    when.is_some_and(|d| d >= request.start_date && d <= request.end_date);
                sources.push(Source {
                    id: format!("s{}", sources.len() + 1),
                    task_id: task.clone(),
                    title: title.clone(),
                    kind,
                    locator,
                    event_date: when,
                    in_period,
                    historical_outcome: state == "completed"
                        && !in_period
                        && when.is_some()
                        && matches!(
                            kind,
                            SourceKind::CompletionEvidence
                                | SourceKind::CompletionReport
                                | SourceKind::WorkLog
                        ),
                    activity: None,
                    compression_budget: compress.then_some(end),
                    text: if compress {
                        text.to_owned()
                    } else {
                        text[..end].to_owned()
                    },
                });
            };
            let mut logs=connection.prepare(
            "SELECT id,created_at,body FROM task_work_log_entries WHERE task_id=?1 AND trim(body)<>''
             ORDER BY CASE WHEN (CASE WHEN length(created_at)=10 THEN date(created_at)
                 ELSE date(created_at,'localtime') END) BETWEEN ?2 AND ?3 THEN 0 ELSE 1 END,
                 julianday(created_at) DESC,id LIMIT 10").map_err(err)?;
            let mut rows = logs
                .query_map(
                    params![
                        task,
                        request.start_date.to_string(),
                        request.end_date.to_string()
                    ],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                        ))
                    },
                )
                .map_err(err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(err)?;
            rows.sort_by_key(|(_, stamp, _)| {
                !date(stamp).is_some_and(|d| d >= request.start_date && d <= request.end_date)
            });
            let completion: Option<(String, String, String, String)> = connection
                .query_row(
                    "SELECT id,created_at,evidence,report FROM task_completions
             WHERE task_id=?1 AND (trim(evidence)<>'' OR trim(report)<>'')
             ORDER BY CASE WHEN ?4='completed' OR (CASE WHEN length(created_at)=10 THEN date(created_at)
                 ELSE date(created_at,'localtime') END) BETWEEN ?2 AND ?3 THEN 0 ELSE 1 END,
                 julianday(created_at) DESC,id LIMIT 1",
                    params![
                        task,
                        request.start_date.to_string(),
                        request.end_date.to_string(),
                        state
                    ],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()
                .map_err(err)?;
            if let Some((id, when, evidence, report)) = completion {
                push(
                    SourceKind::CompletionEvidence,
                    format!("completion:{id}"),
                    &when,
                    &evidence,
                    per / 8,
                );
                push(
                    SourceKind::CompletionReport,
                    format!("completion:{id}:report"),
                    &when,
                    &report,
                    per / 4,
                );
            }
            // Use only the persisted, redacted final answer of a successful Run linked
            // to this task and its own Work Log. No live Codex, transcripts or tool output.
            let run: Option<(String, i64, String, String)> = connection
                .query_row(
                    "SELECT r.id,r.revision,r.finished_at,r.final_report
                 FROM task_work_session_runs r JOIN task_work_log_entries l
                   ON l.id=r.work_log_entry_id AND l.task_id=r.task_id
                 WHERE r.task_id=?1 AND r.status='succeeded' AND r.finished_at IS NOT NULL
                   AND trim(r.final_report)<>'' AND
                   (?4='completed' OR (CASE WHEN length(r.finished_at)=10 THEN date(r.finished_at)
                         ELSE date(r.finished_at,'localtime') END) BETWEEN ?2 AND ?3)
                 ORDER BY julianday(r.finished_at) DESC,r.id LIMIT 1",
                    params![
                        task,
                        request.start_date.to_string(),
                        request.end_date.to_string(),
                        state
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()
                .map_err(err)?;
            // Reserve space for each primary record type independently of
            // specification and published Knowledge background.
            let log_share = (per / 3).checked_div(rows.len()).unwrap_or(0);
            for (id, when, body) in &rows {
                push(
                    SourceKind::WorkLog,
                    format!("work_log:{id}"),
                    when,
                    body,
                    log_share,
                );
            }
            if let Some((id, revision, finished, text)) = run {
                if date(&finished).is_some_and(|when| {
                    state == "completed" || (when >= request.start_date && when <= request.end_date)
                }) {
                    push(
                        SourceKind::RunFinalReport,
                        format!("run:{id}:revision:{revision}:final_report"),
                        &finished,
                        &text,
                        per / 6,
                    );
                }
            }
            // Non-goals are a persisted task revision field, not inferred from
            // activity or completion. Keep their exact source independently of
            // the long detail/specification prefix, using its reserved slice.
            // Primary work/completion records above retain their original budgets.
            push(
                SourceKind::Specification,
                format!("task:{task}:revision:{revision}:non_goals"),
                &updated,
                &non_goals,
                non_goal_budget,
            );
            push(
                SourceKind::Specification,
                format!("task:{task}:revision:{revision}"),
                &updated,
                &specification,
                per / 10,
            );
            let knowledge:Option<(i64,String,String)>=connection.query_row(
            "SELECT v.revision,v.created_at,v.body_markdown FROM knowledge_pointers p JOIN knowledge_draft_versions v ON v.task_id=p.task_id AND v.revision=p.published_revision WHERE p.task_id=? AND v.quality_state='valid'",
            [task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))
        ).optional().map_err(err)?;
            if let Some((revision, when, body)) = knowledge {
                push(
                    SourceKind::PublishedKnowledge,
                    format!("knowledge:{task}:revision:{revision}"),
                    &when,
                    &body,
                    per / 20,
                );
            }
            if sources.len() == start {
                sources.push(Source {
                    id: format!("s{}", sources.len() + 1),
                    task_id: task.clone(),
                    title,
                    kind: SourceKind::Specification,
                    locator: format!("task:{task}:revision:{revision}"),
                    event_date: None,
                    in_period: false,
                    text: String::new(),
                    activity: None,
                    historical_outcome: false,
                    compression_budget: None,
                });
            }
            let activity = task_activity(connection, task, request)?;
            sources.push(Source {
                id: format!("s{}", sources.len() + 1),
                task_id: task.clone(),
                title: sources[start].title.clone(),
                kind: SourceKind::TaskActivity,
                locator: format!("task:{task}:activity"),
                event_date: None,
                in_period: false,
                text: String::new(),
                activity,
                historical_outcome: false,
                compression_budget: None,
            });
        }
        Ok(sources)
    }
}

// Compute activity from dated persisted records, not from what happened to fit
// into the model prompt. Undatable records prevent claiming no changes.
fn task_activity(
    connection: &Connection,
    task: &str,
    request: &Request,
) -> Result<Option<TaskActivity>, String> {
    let mut statement = connection.prepare(
        "SELECT created_at FROM task_work_log_entries WHERE task_id=?1
         UNION ALL SELECT created_at FROM task_completions WHERE task_id=?1
         UNION ALL SELECT created_at FROM task_state_transitions WHERE task_id=?1
         UNION ALL SELECT created_at FROM task_revisions WHERE task_id=?1
         UNION ALL SELECT last_user_activity_at FROM tasks WHERE id=?1
         UNION ALL SELECT created_at FROM task_decisions WHERE task_id=?1
         UNION ALL SELECT finished_at FROM task_work_session_runs WHERE task_id=?1 AND finished_at IS NOT NULL"
    ).map_err(err)?;
    let mut last_before_period = None;
    let mut recorded_change_in_period = false;
    let mut undated = false;
    for stamp in statement
        .query_map([task], |row| row.get::<_, String>(0))
        .map_err(err)?
    {
        match date(&stamp.map_err(err)?) {
            Some(day) if day < request.start_date => {
                last_before_period = last_before_period.max(Some(day));
            }
            Some(day) if day <= request.end_date => recorded_change_in_period = true,
            Some(_) => {}
            None => undated = true,
        }
    }
    Ok((!undated).then_some(TaskActivity {
        last_before_period,
        recorded_change_in_period,
    }))
}
