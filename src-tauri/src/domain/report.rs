use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub(crate) const MARKER: &str = "llm_wiki_kind: report";
pub(crate) const KIND: &str = "report_writing";

pub(crate) fn private_report(path: &str, body: &str) -> bool {
    let path = path.replace('\\', "/");
    let managed = path.split_once('/').is_some_and(|(dir, name)| {
        dir.eq_ignore_ascii_case("Reports")
            && (name
                .split_once('/')
                .is_some_and(|(folder, _)| folder.eq_ignore_ascii_case("Drafts"))
                || name
                    .strip_prefix("report-")
                    .and_then(|s| s.strip_suffix(".md"))
                    .and_then(|s| uuid::Uuid::parse_str(s).ok())
                    .is_some())
    });
    if managed {
        return true;
    }
    let mut lines = body.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some("---") {
        return false;
    }
    let mut marker_present = false;
    let mut header = Vec::new();
    for line in lines.take_while(|line| line.trim() != "---") {
        if line.trim() == MARKER {
            return true;
        }
        marker_present |= line.contains("llm_wiki_kind");
        header.push(line);
    }
    marker_present
        && serde_yaml::from_str::<serde_yaml::Value>(&header.join("\n"))
            .ok()
            .and_then(|value| value["llm_wiki_kind"].as_str().map(str::to_owned))
            .is_some_and(|kind| kind == "report")
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Request {
    pub operation_id: uuid::Uuid,
    pub audience: String,
    pub tone: String,
    pub locale: String,
    #[serde(default = "default_period_mode")]
    pub period_mode: String,
    pub start_date: chrono::NaiveDate,
    pub end_date: chrono::NaiveDate,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Block {
    Task {
        id: String,
        task_id: String,
        intent: Intent,
        emphasis: String,
    },
    Extra {
        id: String,
        title: String,
        instruction: String,
        #[serde(default)]
        task_ids: Option<Vec<String>>,
    },
    Toc {
        id: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instruction: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Intent {
    Report,
    Decision,
}

impl Block {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::Task { id, .. } | Self::Extra { id, .. } | Self::Toc { id, .. } => id,
        }
    }
}

fn default_period_mode() -> String {
    "week".into()
}

impl Request {
    pub(crate) fn validate(&self) -> Result<(), String> {
        fn bounded(value: &str, max: usize) -> bool {
            !value.trim().is_empty() && value.chars().count() <= max
        }
        if !matches!(self.period_mode.as_str(), "week" | "month" | "custom")
            || !matches!(self.locale.as_str(), "ko" | "en")
            || !bounded(&self.audience, 160)
            || !bounded(&self.tone, 1000)
            || self.start_date > self.end_date
            || self.blocks.len() > 30
        {
            return Err("invalid_input".into());
        }
        let mut ids = HashSet::new();
        let mut tasks = HashSet::new();
        let mut toc = false;
        for block in &self.blocks {
            let id = block.id();
            if !bounded(id, 80)
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                || !ids.insert(id)
            {
                return Err("invalid_input".into());
            }
            match block {
                Block::Task {
                    task_id, emphasis, ..
                } if bounded(task_id, 160)
                    && emphasis.chars().count() <= 2000
                    && tasks.insert(task_id.as_str()) => {}
                Block::Extra {
                    title, instruction, ..
                } if bounded(title, 160)
                    && bounded(instruction, 2000)
                    && !title.contains(['\r', '\n']) => {}
                Block::Toc {
                    title, instruction, ..
                } if bounded(title, 160)
                    && !title.contains(['\r', '\n'])
                    && instruction
                        .as_deref()
                        .is_none_or(|value| bounded(value, 1000))
                    && !toc =>
                {
                    toc = true;
                }
                _ => return Err("invalid_input".into()),
            }
        }
        if tasks.is_empty() || tasks.len() > 12 || self.blocks.iter().any(|block| matches!(block, Block::Extra { task_ids, .. } if task_ids.as_ref().is_some_and(|scope| scope.iter().any(|id| !tasks.contains(id.as_str()))))) {
            return Err("invalid_input".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Source {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub kind: SourceKind,
    pub locator: String,
    pub event_date: Option<chrono::NaiveDate>,
    pub in_period: bool,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub historical_outcome: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<TaskActivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compression_budget: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskActivity {
    pub last_before_period: Option<chrono::NaiveDate>,
    pub recorded_change_in_period: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SourceKind {
    Specification,
    WorkLog,
    CompletionEvidence,
    CompletionReport,
    RunFinalReport,
    PublishedKnowledge,
    TaskActivity,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClaimKind {
    Fact,
    Plan,
    Background,
    DecisionRequest,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InputClaim {
    pub id: String,
    pub status: String,
    pub kind: ClaimKind,
    pub text: String,
    pub source_id: String,
    pub quote: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InputSection {
    pub block_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    pub claims: Vec<InputClaim>,
    pub claim_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelOutput {
    pub sections: Vec<InputSection>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Section {
    pub id: String,
    pub title: String,
    pub body: String,
    pub toc: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Candidate {
    pub title: String,
    pub sections: Vec<Section>,
    pub review_notes: Vec<ReviewNote>,
    pub evidence: Vec<Binding>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewNote {
    pub block_id: String,
    pub title: String,
    pub code: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Binding {
    pub block_id: String,
    pub claim_id: String,
    pub source_id: String,
    pub locator: String,
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendered_line: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_mode: Option<String>,
}

fn single_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn markdown_literal(value: &str) -> String {
    let mut output = String::new();
    for ch in value.chars() {
        if matches!(
            ch,
            '\\' | '[' | ']' | '<' | '>' | '*' | '_' | '#' | '|' | '~' | '&' | '\u{60}'
        ) {
            output.push('\\');
        }
        output.push(ch);
    }
    output
}

fn hesitation(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "미확인",
        "확인 필요",
        "확인되지",
        "불확실",
        "추정",
        "미정",
        "잠정",
        "예상",
        "검증 필요",
        "예정일 미",
        "가능성",
        "unconfirmed",
        "unverified",
        "uncertain",
        "unknown",
        "not yet confirmed",
        "not confirmed",
        "to be confirmed",
        "tbd",
        "tentative",
        "estimated",
        "alleged",
        "possibly",
        "probably",
        "approximately",
        "maybe",
        "appears to",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}

fn digits(value: &str) -> Vec<&str> {
    value
        .split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ',' | '%' | ':'))
        .map(|x| x.trim_matches(['.', ',', ':']))
        .filter(|x| x.bytes().any(|b| b.is_ascii_digit()))
        .collect()
}

// Deterministic script and literal checks are only a first filter. A model
// heading must also pass independent semantic verification before rendering.
fn heading_script(text: &str, locale: &str) -> bool {
    let hangul = |ch| matches!(ch, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{ac00}'..='\u{d7af}');
    text.chars()
        .all(|ch| !ch.is_alphabetic() || ch.is_ascii_alphabetic() || (locale == "ko" && hangul(ch)))
        && if locale == "ko" {
            text.chars().any(hangul)
        } else {
            text.chars().any(|ch| ch.is_ascii_alphabetic())
        }
}

pub(crate) fn acceptable_heading(heading: &str, source_title: &str, locale: &str) -> bool {
    !heading.is_empty()
        && heading == heading.trim()
        && heading.chars().count() <= 120
        && !heading.chars().any(|ch| {
            ch.is_control()
                || matches!(ch, '[' | ']' | '<' | '>' | '#' | '\u{60}' | '*' | '|' | '\\'
                | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
        })
        && heading_script(heading, locale)
        && !hesitation(heading)
        && !hesitation(source_title)
        && digits(heading) == digits(source_title)
        && heading
            .chars()
            .filter(|c| c.is_numeric())
            .eq(source_title.chars().filter(|c| c.is_numeric()))
}

fn supported(
    claim: &InputClaim,
    source: &Source,
    task_id: &str,
    intent: Intent,
    allow_writer_grounded: bool,
) -> bool {
    let quote = claim.quote.trim();
    let text = claim.text.trim();
    !matches!(
        source.kind,
        SourceKind::RunFinalReport | SourceKind::TaskActivity
    ) && !quote.contains("[separate source excerpt]")
        && !quote.is_empty()
        && quote.chars().count() >= 4
        && quote.len() <= 2048
        && source.text.contains(quote)
        && source.task_id == task_id
        && !text.is_empty()
        && text.chars().count() <= 500
        && (claim.status == "confirmed" || (allow_writer_grounded && claim.status == "writer_grounded"))
        // Default retains the historical lexical filter. The declarative
        // writer-grounded workflow owns epistemic judgment, including
        // recorded pending decisions; native keeps exact source/numeric checks.
        && (allow_writer_grounded || (!hesitation(text) && !hesitation(quote)))
        && digits(text)
            .iter()
            .all(|digit| digits(quote).contains(digit))
        && match claim.kind {
            ClaimKind::Fact => {
                (source.in_period || (source.historical_outcome && source.event_date.is_some()))
                    && matches!(
                        source.kind,
                        SourceKind::WorkLog
                            | SourceKind::CompletionEvidence
                            | SourceKind::CompletionReport
                    )
            }
            ClaimKind::Plan => source.kind == SourceKind::Specification,
            ClaimKind::Background => true,
            ClaimKind::DecisionRequest => {
                intent == Intent::Decision
                    && source.kind != SourceKind::PublishedKnowledge
                    && !source.historical_outcome
            }
        }
}

fn line(claim: &InputClaim, source: &Source, locale: &str) -> String {
    if let (true, Some(day)) = (source.historical_outcome, source.event_date) {
        let label = if locale == "ko" {
            "기간 밖 기록"
        } else {
            "Outside reporting period"
        };
        return format!(
            "- {label} ({day}): {}",
            markdown_literal(&single_line(&claim.text))
        );
    }
    let prefix = match (claim.kind, locale) {
        (ClaimKind::Plan, "ko") => "계획: ",
        (ClaimKind::Plan, _) => "Plan: ",
        (ClaimKind::Background, "ko") => "배경: ",
        (ClaimKind::Background, _) => "Background: ",
        (ClaimKind::DecisionRequest, "ko") => "결정 요청: ",
        (ClaimKind::DecisionRequest, _) => "Decision requested: ",
        _ => "",
    };
    format!("- {prefix}{}", markdown_literal(&single_line(&claim.text)))
}

#[cfg(test)]
pub(crate) fn candidate(
    request: &Request,
    sources: &[Source],
    output: ModelOutput,
) -> Result<Candidate, String> {
    candidate_with_mode(request, sources, output, false)
}

/// Writer-grounded output is enabled only by the selected workflow. The
/// native domain still checks source/quote/date/scope and identifier integrity,
/// but does not represent a single writer's analysis as independent review.
pub(crate) fn candidate_with_mode(
    request: &Request,
    sources: &[Source],
    output: ModelOutput,
    allow_writer_grounded: bool,
) -> Result<Candidate, String> {
    let expected = request
        .blocks
        .iter()
        .filter(|b| !matches!(b, Block::Toc { .. }))
        .map(Block::id)
        .collect::<HashSet<_>>();
    let mut resolved = HashMap::new();
    for section in output.sections {
        if !expected.contains(section.block_id.as_str())
            || section.claims.len() > 16
            || section.claim_ids.len() > 16
            || resolved.insert(section.block_id.clone(), section).is_some()
        {
            return Err("invalid_result: invalid sections".into());
        }
    }
    let source_map = sources
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect::<HashMap<_, _>>();
    let mut validated = HashMap::new();
    let mut claim_ids = HashSet::new();
    let mut by_block = HashMap::new();
    let mut notes = vec![];
    let mut evidence = vec![];
    let mut task_number = 0;
    for block in &request.blocks {
        if let Block::Task {
            id,
            task_id,
            intent,
            ..
        } = block
        {
            task_number += 1;
            let title = sources
                .iter()
                .find(|s| s.task_id == *task_id)
                .map(|s| s.title.as_str())
                .unwrap_or(if request.locale == "ko" {
                    "선택한 태스크"
                } else {
                    "Selected task"
                });
            let mut lines = vec![];
            let mut rejected = false;
            if let Some(section) = resolved.get(id) {
                if !section.claim_ids.is_empty() {
                    return Err("invalid_result: task references".into());
                }
                for claim in &section.claims {
                    if claim.id.len() > 80
                        || claim.id.is_empty()
                        || !claim_ids.insert(claim.id.as_str())
                    {
                        return Err("invalid_result: claim identifiers".into());
                    }
                    let Some(source) = source_map
                        .get(claim.source_id.as_str())
                        .copied()
                        .filter(|s| supported(claim, s, task_id, *intent, allow_writer_grounded))
                    else {
                        rejected = true;
                        continue;
                    };
                    let rendered = line(claim, source, &request.locale);
                    if lines.contains(&rendered) {
                        continue;
                    }
                    evidence.push(Binding {
                        block_id: id.clone(),
                        claim_id: claim.id.clone(),
                        source_id: source.id.clone(),
                        locator: source.locator.clone(),
                        quote: claim.quote.clone(),
                        rendered_line: Some(rendered.clone()),
                        source_title: Some(source.title.clone()),
                        verification_mode: (claim.status == "writer_grounded")
                            .then(|| "writer_grounded".into()),
                    });
                    validated.insert(claim.id.as_str(), (task_id.as_str(), rendered.clone()));
                    lines.push(rendered);
                }
            }
            if lines.is_empty() || rejected {
                notes.push(ReviewNote {
                    block_id: id.clone(),
                    title: title.to_owned(),
                    code: if lines.is_empty() {
                        "no_supported_content".into()
                    } else {
                        "unsupported_content_omitted".into()
                    },
                });
            }
            if let Some(activity) = sources
                .iter()
                .filter(|source| source.task_id == *task_id)
                .find_map(|source| source.activity.as_ref())
                .filter(|activity| !activity.recorded_change_in_period)
            {
                let end = request.end_date;
                lines.push(match (request.locale.as_str(), activity.last_before_period) {
                    ("ko", Some(last)) => format!("- 마지막 기록: {last}. 이후 {end}까지 기록된 변경 없음."),
                    ("ko", None) => format!("- 보고 기간({}~{end})에 기록된 변경 없음.", request.start_date),
                    (_, Some(last)) => format!("- Last recorded activity: {last}. No subsequent changes recorded through {end}."),
                    (_, None) => format!("- No changes recorded during the reporting period ({} to {end}).", request.start_date),
                });
            }
            let heading = resolved
                .get(id)
                .and_then(|section| section.heading.as_deref())
                .filter(|heading| acceptable_heading(heading, title, &request.locale))
                .map(single_line)
                .unwrap_or_else(|| {
                    if heading_script(title, &request.locale) {
                        single_line(title)
                    } else if request.locale == "ko" {
                        format!("태스크 {task_number}")
                    } else {
                        format!("Task {task_number}")
                    }
                });
            by_block.insert(id, (heading, lines));
        }
    }
    let mut sections = Vec::new();
    for block in &request.blocks {
        let (title, lines, toc) = match block {
            Block::Task { id, .. } => {
                let (title, lines) = by_block.remove(&id).expect("selected task");
                (title, lines, false)
            }
            Block::Toc { title, .. } => (single_line(title), vec![], true),
            Block::Extra {
                id,
                title,
                task_ids,
                ..
            } => {
                let mut lines = Vec::new();
                let mut rejected = false;
                if let Some(section) = resolved.get(id) {
                    if !section.claims.is_empty() {
                        return Err(
                            "invalid_result: additional section cannot introduce claims".into()
                        );
                    }
                    for claim_id in &section.claim_ids {
                        if let Some((_, line)) =
                            validated.get(claim_id.as_str()).filter(|(task_id, _)| {
                                task_ids
                                    .as_ref()
                                    .is_none_or(|scope| scope.iter().any(|t| t == *task_id))
                            })
                        {
                            if !lines.contains(line) {
                                lines.push(line.clone());
                            }
                        } else {
                            rejected = true;
                        }
                    }
                }
                if lines.is_empty() || rejected {
                    notes.push(ReviewNote {
                        block_id: id.clone(),
                        title: title.clone(),
                        code: if lines.is_empty() {
                            "no_supported_content".into()
                        } else {
                            "unsupported_content_omitted".into()
                        },
                    });
                }
                (single_line(title), lines, false)
            }
        };
        if !toc && lines.is_empty() {
            continue;
        }
        sections.push(Section {
            id: block.id().to_owned(),
            title,
            body: lines.join("\n"),
            toc,
        });
    }
    if sections.iter().all(|s| s.toc) {
        sections.clear();
    }
    let title = if request.locale == "ko" {
        "업무 보고서"
    } else {
        "Work report"
    };
    Ok(Candidate {
        title: format!("{title} · {} – {}", request.start_date, request.end_date),
        sections,
        review_notes: notes,
        evidence,
    })
}

fn heading_slug(text: &str) -> String {
    let mut slug = String::new();
    for c in single_line(text).chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || matches!(c, '-' | '_') {
            slug.push(c);
        } else if c.is_whitespace() {
            slug.push('-');
        }
    }
    slug
}

fn reserve_heading(base: String, used: &mut HashSet<String>) -> String {
    let mut anchor = base.clone();
    let mut suffix = 1;
    while !used.insert(anchor.clone()) {
        anchor = format!("{base}-{suffix}");
        suffix += 1;
    }
    anchor
}

enum TocStyle {
    Bullets,
    Numbered,
    Compact,
}

fn toc_style(request: &Request, section_id: &str) -> TocStyle {
    let instruction = request.blocks.iter().find_map(|block| match block {
        Block::Toc {
            id, instruction, ..
        } if id == section_id => instruction.as_deref(),
        _ => None,
    });
    // Allowlist display instructions, not a prompt. Ambiguous, negated, or
    // free-form directions get the bullet default.
    match instruction
        .map(|value| single_line(value).to_ascii_lowercase())
        .as_deref()
        .map(|value| {
            value
                .trim_end_matches(['.', '!', '?', '。', '！', '？'])
                .trim_end()
        }) {
        Some("numbered list" | "numbered" | "ordered list" | "번호 목록" | "번호 매기기") => {
            TocStyle::Numbered
        }
        Some("single line" | "one line" | "compact" | "한 줄" | "한줄") => TocStyle::Compact,
        _ => TocStyle::Bullets,
    }
}

pub(crate) fn render(request: &Request, id: &str, title: &str, sections: &[Section]) -> String {
    // No model-controlled frontmatter, provenance quotes, or review notes enter this renderer.
    let mut out = format!("---\n{MARKER}\nreport_id: {id}\nstatus: draft\nlocale: {}\nperiod_start: {}\nperiod_end: {}\n---\n\n# {}\n",request.locale,request.start_date,request.end_date,markdown_literal(&single_line(title)));
    let mut used = HashSet::new();
    reserve_heading(heading_slug(title), &mut used);
    let headings = sections
        .iter()
        .enumerate()
        .map(|(index, section)| {
            let mut heading = single_line(&section.title);
            let mut base = heading_slug(&heading);
            if base.is_empty() {
                let label = if request.locale == "ko" {
                    "섹션"
                } else {
                    "Section"
                };
                heading = format!("{heading} {label} {}", index + 1).trim().to_owned();
                base = heading_slug(&heading);
            }
            let anchor = reserve_heading(base, &mut used);
            (heading, anchor)
        })
        .collect::<Vec<_>>();
    for (section, (heading, _)) in sections.iter().zip(&headings) {
        out.push_str(&format!("\n## {}\n\n", markdown_literal(heading)));
        if section.toc {
            let links = sections
                .iter()
                .zip(&headings)
                .filter(|(target, _)| !target.toc && !target.body.trim().is_empty())
                .map(|(_, (heading, anchor))| {
                    format!("[{}](#{anchor})", markdown_literal(heading))
                });
            match toc_style(request, &section.id) {
                TocStyle::Compact => {
                    out.push_str(&links.collect::<Vec<_>>().join(" · "));
                    out.push('\n');
                }
                style => {
                    for (index, link) in links.enumerate() {
                        match style {
                            TocStyle::Numbered => out.push_str(&format!("{}. {link}\n", index + 1)),
                            _ => out.push_str(&format!("- {link}\n")),
                        }
                    }
                }
            }
        } else {
            out.push_str(section.body.trim());
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        serde_json::from_value(serde_json::json!({"operationId":uuid::Uuid::nil(),"audience":"Lead","tone":"Brief","locale":"en","startDate":"2026-11-25","endDate":"2026-12-01","blocks":[
            {"type":"toc","id":"toc","title":"Contents"},{"type":"extra","id":"summary","title":"Summary","instruction":"Choose the most useful claims"},
            {"type":"task","id":"one","taskId":"t1","intent":"report","emphasis":""},
            {"type":"task","id":"two","taskId":"t2","intent":"decision","emphasis":""}
        ]})).unwrap()
    }

    #[test]
    fn toc_reserves_colliding_suffixes_and_avoids_empty_fragments() {
        let sections: Vec<_> = ["Contents", "Launch", "Launch", "Launch-1", "!!!"]
            .into_iter()
            .enumerate()
            .map(|(i, title)| Section {
                id: format!("s{i}"),
                title: title.into(),
                body: "Content".into(),
                toc: i == 0,
            })
            .collect();
        let markdown = render(&request(), "test", "Update", &sections);
        assert!(markdown.contains("[Launch](#launch)"));
        assert!(markdown.contains("[Launch](#launch-1)"));
        assert!(markdown.contains("[Launch-1](#launch-1-1)"));
        assert!(markdown.contains("[!!! Section 5](#-section-5)"));
        assert!(!markdown.contains("](#)"));
    }

    #[test]
    fn toc_instruction_is_optional_deterministic_and_bound_to_real_ordered_sections() {
        let mut req = request();
        assert!(serde_json::to_value(&req).unwrap()["blocks"][0]
            .get("instruction")
            .is_none());
        let sections = [
            Section {
                id: "toc".into(),
                title: "Edited contents".into(),
                body: String::new(),
                toc: true,
            },
            Section {
                id: "two".into(),
                title: "Edited second".into(),
                body: "A result".into(),
                toc: false,
            },
            Section {
                id: "empty".into(),
                title: "Empty proposed content".into(),
                body: "  ".into(),
                toc: false,
            },
            Section {
                id: "one".into(),
                title: "Edited first".into(),
                body: "Another result".into(),
                toc: false,
            },
        ];
        for (instruction, expected) in [
            (
                "번호 목록。",
                "1. [Edited second](#edited-second)\n2. [Edited first](#edited-first)",
            ),
            (
                "NUMBERED   LIST",
                "1. [Edited second](#edited-second)\n2. [Edited first](#edited-first)",
            ),
            (
                "Single line",
                "[Edited second](#edited-second) · [Edited first](#edited-first)",
            ),
            (
                "한 줄",
                "[Edited second](#edited-second) · [Edited first](#edited-first)",
            ),
            (
                "not a numbered list; invent a heading",
                "- [Edited second](#edited-second)\n- [Edited first](#edited-first)",
            ),
        ] {
            let Block::Toc {
                instruction: style, ..
            } = &mut req.blocks[0]
            else {
                panic!()
            };
            *style = Some(instruction.into());
            req.validate().unwrap();
            let md = render(&req, "test", "Update", &sections);
            assert!(md.contains(expected), "{md}");
            assert!(!md.contains("](#empty-proposed-content)"));
            assert!(!md.contains("invent a heading"));
        }
        let mut other = sections;
        other[0].id = "unbound".into();
        assert!(render(&req, "test", "Update", &other).contains("- [Edited second]"));
    }

    #[test]
    fn uncertainty_is_never_rendered_even_in_summary_or_toc() {
        let req = request();
        req.validate().unwrap();
        let source = Source {
            id: "s1".into(),
            task_id: "t1".into(),
            title: "Pilot".into(),
            activity: None,
            compression_budget: None,
            historical_outcome: false,
            kind: SourceKind::WorkLog,
            locator: "work:1".into(),
            event_date: Some(req.end_date),
            in_period: true,
            text: "Verified 12 migrations. Estimated 95 skipped jobs.".into(),
        };
        let output=serde_json::from_value(serde_json::json!({"sections":[
            {"blockId":"summary","claims":[],"claimIds":["ok","guess","invented","other"]},
            {"blockId":"one","claimIds":[],"claims":[
                {"id":"ok","status":"confirmed","kind":"fact","text":"Verified 12 migrations.","sourceId":"s1","quote":"Verified 12 migrations."},
                {"id":"guess","status":"confirmed","kind":"fact","text":"95 jobs were skipped.","sourceId":"s1","quote":"Estimated 95 skipped jobs."},
                {"id":"invented","status":"confirmed","kind":"fact","text":"Verified 13 migrations.","sourceId":"s1","quote":"Verified 12 migrations."}
            ]},
            {"blockId":"two","claimIds":[],"claims":[{"id":"other","status":"confirmed","kind":"fact","text":"Verified 12 migrations.","sourceId":"s1","quote":"Verified 12 migrations."}]}
        ]})).unwrap();
        let result = candidate(&req, &[source], output).unwrap();
        assert_eq!(result.evidence.len(), 1);
        assert_eq!(result.review_notes.len(), 3);
        let md = render(&req, "test", &result.title, &result.sections);
        assert_eq!(md.matches("Verified 12 migrations").count(), 2);
        for forbidden in [
            "95",
            "13",
            "Selected task",
            "no_supported_content",
            "unsupported_content_omitted",
        ] {
            assert!(!md.contains(forbidden));
        }
    }

    #[test]
    fn empty_output_omits_toc_and_filename_or_marker_isolated() {
        let req = request();
        assert!(candidate(&req, &[], ModelOutput { sections: vec![] })
            .unwrap()
            .sections
            .is_empty());
        assert!(private_report(
            "Moved.md",
            "---\r\nllm_wiki_kind: report\r\n---\r\nbody"
        ));
        assert!(private_report(
            "Reports/report-00000000-0000-0000-0000-000000000000.md",
            "changed externally"
        ));
        assert!(private_report(
            "Reports/Drafts/Quarterly note.md",
            "changed externally"
        ));
        assert!(!private_report(
            "Reports/Meeting notes.md",
            "---\ntitle: Notes\n---\n"
        ));
        assert!(!private_report(
            "Knowledge/Notes.md",
            "Body\nllm_wiki_kind: report\n"
        ));
    }
}

#[cfg(test)]
mod shared_request_contract {
    use super::Request;
    use serde_json::Value;

    #[test]
    fn matches_frontend_report_contract_fixtures() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/report-request-contract.json"
        ))
        .expect("shared report fixture JSON");
        for row in fixture["cases"].as_array().unwrap() {
            let mut request = fixture["request"].clone();
            request
                .as_object_mut()
                .unwrap()
                .extend(row["patch"].as_object().unwrap().clone());
            let is_valid = serde_json::from_value::<Request>(request)
                .is_ok_and(|request| request.validate().is_ok());
            assert_eq!(is_valid, row["valid"].as_bool().unwrap(), "{}", row["name"]);
        }
    }
}
