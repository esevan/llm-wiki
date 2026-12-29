//! Lossless report quotation transport for the opt-in compact batch workflow.
//! The original collected records remain intact; request-local aliases only
//! avoid repeating exact quotations and canonical source metadata in output.
use crate::domain::report::{Block, Request, Source, SourceKind};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const MAX_QUOTE_BYTES: usize = 2048;
const MAX_QUOTES: usize = 4096;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct QuoteEntry {
    q: String,
    source_id: String,
    task_id: String,
    locator: String,
    quote: String,
}

pub(super) struct Catalog {
    entries: Vec<QuoteEntry>,
    task_address: BTreeMap<String, String>,
}

// Full short records and exact sentence/clause spans. Periods in decimals are
// not boundaries; long spans are additionally split on UTF-8 boundaries.
fn quote_spans<'a>(source: &'a str) -> Vec<&'a str> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |text: &'a str| {
        let text = text.trim();
        if text.chars().count() >= 4 && text.len() <= MAX_QUOTE_BYTES && seen.insert(text) {
            result.push(text);
        }
    };
    push(source);
    let mut start = 0;
    for (index, ch) in source.char_indices() {
        let end = index + ch.len_utf8();
        let boundary = ch == '\n'
            || (matches!(ch, '.' | '!' | '?' | ';' | '。' | '！' | '？')
                && source[end..].chars().next().is_none_or(char::is_whitespace));
        if boundary {
            push(&source[start..end]);
            start = end;
        }
    }
    push(&source[start..]);
    // Always provide an alias for every sufficiently long source, even if no
    // sentence delimiter occurred. Optional exact substring may cross chunks.
    if source.len() > MAX_QUOTE_BYTES {
        let mut start = 0;
        while start < source.len() {
            let mut end = (start + MAX_QUOTE_BYTES).min(source.len());
            while !source.is_char_boundary(end) {
                end -= 1;
            }
            push(&source[start..end]);
            start = end;
        }
    }
    result
}

impl Catalog {
    pub(super) fn new(request: &Request, sources: &[Source]) -> Result<Self, String> {
        let mut entries = Vec::new();
        let mut source_ids = HashSet::new();
        for source in sources {
            if !source_ids.insert(source.id.as_str()) {
                return Err("duplicate_report_source_id".into());
            }
            if matches!(
                source.kind,
                SourceKind::TaskActivity | SourceKind::RunFinalReport
            ) {
                continue;
            }
            for quote in quote_spans(&source.text) {
                if entries.len() >= MAX_QUOTES {
                    return Err("report_quote_catalog_limit".into());
                }
                entries.push(QuoteEntry {
                    q: format!("Q{}", entries.len() + 1),
                    source_id: source.id.clone(),
                    task_id: source.task_id.clone(),
                    locator: source.locator.clone(),
                    quote: quote.to_owned(),
                });
            }
        }
        let mut task_address = BTreeMap::new();
        for (position, block) in request
            .blocks
            .iter()
            .filter(|b| matches!(b, Block::Task { .. }))
            .enumerate()
        {
            task_address.insert(block.id().to_owned(), format!("t{}-c", position + 1));
        }
        Ok(Self {
            entries,
            task_address,
        })
    }
    pub(super) fn wire(&self) -> Value {
        json!({"quotationCatalog":self.entries,"taskAddress":self.task_address})
    }

    pub(super) fn restore(
        &self,
        request: &Request,
        sources: &[Source],
        value: Value,
    ) -> Result<Value, String> {
        let raw = value["sections"]
            .as_array()
            .ok_or("compact_report_sections_missing")?;
        let mut sections = Vec::new();
        let mut block_ids = HashSet::new();
        for section in raw {
            let id = section["blockId"]
                .as_str()
                .ok_or("compact_report_block_id_missing")?;
            if !block_ids.insert(id) {
                return Err("compact_report_duplicate_block".into());
            }
            let block = request
                .blocks
                .iter()
                .find(|b| b.id() == id)
                .ok_or("compact_report_unknown_block")?;
            let claims = section["claims"]
                .as_array()
                .ok_or("compact_report_claims_missing")?;
            let selections = section["claimIds"]
                .as_array()
                .ok_or("compact_report_claim_ids_missing")?;
            if claims.len() > 16 || selections.len() > 16 {
                return Err("compact_report_section_limit".into());
            }
            let mut restored = Vec::new();
            match block {
                Block::Task { task_id, .. } => {
                    if !selections.is_empty() {
                        return Err("compact_report_task_selection".into());
                    }
                    let prefix = self
                        .task_address
                        .get(id)
                        .ok_or("compact_report_address_missing")?;
                    for (position, claim) in claims.iter().enumerate() {
                        let alias = claim["q"]
                            .as_str()
                            .ok_or("compact_report_quote_alias_missing")?;
                        let entry = self
                            .entries
                            .iter()
                            .find(|e| e.q == alias)
                            .ok_or("compact_report_quote_alias_unknown")?;
                        let source = sources
                            .iter()
                            .find(|s| {
                                s.id == entry.source_id
                                    && s.task_id == entry.task_id
                                    && s.locator == entry.locator
                            })
                            .ok_or("compact_report_source_changed")?;
                        if task_id != &entry.task_id {
                            return Err("compact_report_quote_scope".into());
                        }
                        let quote = match claim.get("s") {
                            Some(value) => value
                                .as_str()
                                .ok_or("compact_report_quote_substring_type")?,
                            None => &entry.quote,
                        };
                        if quote.trim() != quote
                            || quote.chars().count() < 4
                            || quote.len() > MAX_QUOTE_BYTES
                            || !source.text.contains(quote)
                        {
                            return Err("compact_report_quote_not_exact".into());
                        }
                        // A compact claim row is explicitly a writer-selected
                        // supported proposal, so this canonical status is the
                        // existing writer input representation, not a native
                        // independent confirmation. The workflow finalizer tags
                        // it writer_grounded after the ordinary native checks.
                        restored.push(json!({"id":format!("{prefix}{position}"),"status":"confirmed","kind":claim["k"],"text":claim["t"],"sourceId":entry.source_id,"quote":quote}));
                    }
                }
                Block::Extra { .. } => {
                    if !claims.is_empty() {
                        return Err("compact_report_extra_claims".into());
                    }
                }
                Block::Toc { .. } => return Err("compact_report_toc_claims".into()),
            }
            let mut output = json!({"blockId":id,"claims":restored,"claimIds":selections});
            if let Some(heading) = section.get("heading") {
                output["heading"] = heading.clone();
            }
            sections.push(output);
        }
        Ok(json!({"sections":sections}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Request, Vec<Source>) {
        let request:Request=serde_json::from_value(json!({"operationId":uuid::Uuid::nil(),"audience":"Lead","tone":"Brief","locale":"en","startDate":"2026-10-01","endDate":"2026-10-02","blocks":[
            {"type":"task","id":"one","taskId":"a","intent":"report","emphasis":""},
            {"type":"extra","id":"summary","title":"Summary","instruction":"Only a","taskIds":["a"]},
            {"type":"task","id":"two","taskId":"b","intent":"report","emphasis":""}]})).unwrap();
        let source = |id: &str, task: &str| Source {
            id: id.into(),
            task_id: task.into(),
            title: task.into(),
            kind: SourceKind::WorkLog,
            locator: format!("log:{id}"),
            event_date: Some(request.end_date),
            in_period: true,
            historical_outcome: false,
            activity: None,
            compression_budget: None,
            text: "Quoted $56.24 tax. No order or payment before written approval.".into(),
        };
        let sources = vec![source("s1", "a"), source("s2", "b")];
        (request, sources)
    }
    #[test]
    fn compact_quotes_preserve_exact_identity_numeric_text_and_stable_addresses() {
        let (request, sources) = fixture();
        let catalogue = Catalog::new(&request, &sources).unwrap();
        let a = catalogue
            .entries
            .iter()
            .find(|e| e.source_id == "s1" && e.quote == "Quoted $56.24 tax.")
            .unwrap();
        let b = catalogue
            .entries
            .iter()
            .find(|e| e.source_id == "s2" && e.quote == a.quote)
            .unwrap();
        assert_ne!(a.q, b.q);
        let compact = json!({"sections":[
            {"blockId":"one","claims":[{"q":a.q,"k":"fact","t":"Quoted $56.24 tax."}],"claimIds":[]},
            {"blockId":"summary","claims":[],"claimIds":["t1-c0","t2-c0"]},
            {"blockId":"two","claims":[{"q":b.q,"s":"No order or payment before written approval.","k":"fact","t":"No order or payment before written approval."}],"claimIds":[]}
        ]});
        let canonical = catalogue
            .restore(&request, &sources, compact.clone())
            .unwrap();
        assert_eq!(
            canonical["sections"][0]["claims"][0],
            json!({"id":"t1-c0","status":"confirmed","kind":"fact","text":"Quoted $56.24 tax.","sourceId":"s1","quote":"Quoted $56.24 tax."})
        );
        assert_eq!(canonical["sections"][2]["claims"][0]["id"], "t2-c0");
        assert_eq!(
            canonical["sections"][2]["claims"][0]["quote"],
            "No order or payment before written approval."
        );
        let result = crate::domain::report::candidate_with_mode(
            &request,
            &sources,
            serde_json::from_value(canonical).unwrap(),
            true,
        )
        .unwrap();
        assert_eq!(result.evidence.len(), 2);
        assert_eq!(result.evidence[0].locator, "log:s1");
        let summary = result.sections.iter().find(|x| x.id == "summary").unwrap();
        assert!(summary.body.contains("$56.24"));
        assert!(!summary.body.contains("No order or payment"));
        for invalid in [
            json!({"q":b.q,"k":"fact","t":"Wrong scope"}),
            json!({"q":"Q99999","k":"fact","t":"Unknown"}),
            json!({"q":a.q,"k":"fact","t":"Invented","s":"invented quote"}),
            json!({"q":a.q,"k":"fact","t":"Invented","s":42}),
        ] {
            let mut value = compact.clone();
            value["sections"][0]["claims"][0] = invalid;
            assert!(catalogue.restore(&request, &sources, value).is_err());
        }
    }
}
