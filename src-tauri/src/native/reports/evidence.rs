use super::{date, err, ELIGIBLE_TASKS};
use crate::domain::report::{Block, Request, Source, SourceKind};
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
            let (revision,title,specification,updated): (i64,String,String,String)=connection.query_row(
            &format!("{ELIGIBLE_TASKS} SELECT revision,title,detail||char(10)||outcome||char(10)||scope||char(10)||validation_criteria,created_at FROM report_tasks WHERE id=?"),
            [task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))
        ).optional().map_err(err)?.ok_or_else(|| format!("missing_task:{task}"))?;
            let mut left = per;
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
                let mut end = len;
                if len < text.len() {
                    end = text[..len]
                        .rfind(['\n', '.', '!', '?', '。', '！', '？'])
                        .map(|p| p + text[p..].chars().next().unwrap().len_utf8())
                        .unwrap_or(0);
                }
                if end == 0 {
                    return;
                }
                left -= end;
                let when = date(when);
                sources.push(Source {
                    id: format!("s{}", sources.len() + 1),
                    task_id: task.clone(),
                    title: title.clone(),
                    kind,
                    locator,
                    event_date: when,
                    in_period: when
                        .is_some_and(|d| d >= request.start_date && d <= request.end_date),
                    text: text[..end].to_owned(),
                });
            };
            push(
                SourceKind::Specification,
                format!("task:{task}:revision:{revision}"),
                &updated,
                &specification,
                (per / 5).max(100),
            );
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
             WHERE task_id=? AND (trim(evidence)<>'' OR trim(report)<>'')
             ORDER BY julianday(created_at) DESC,id LIMIT 1",
                    [task],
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
                    per / 6,
                );
                push(
                    SourceKind::CompletionReport,
                    format!("completion:{id}:report"),
                    &when,
                    &report,
                    per / 6,
                );
            }
            // Preserve some budget for published Knowledge even when logs are long.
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
                    per / 5,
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
                });
            }
        }
        Ok(sources)
    }
}
