//! Opt-in synthetic operation contract benchmark. No real Vault, settings, task
//! database or OAuth credentials are accessed. Each case tests the provider
//! interface, not the full native workflow or approval/persistence behavior.
use crate::agents::{
    agent_contract, contracts, definition, operation_prompt, workflow::Workflow,
    workflow_declaration, AgentController, AgentKind, ResponseKind,
};
use crate::workflow_foundation::{
    build_prompt, normalize_prompt_output, structured_output, validate_prompt_output, PromptId,
    ALL_PROMPT_IDS,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

const RAW: &[&str] = &[
    "report_cleanup",
    "report_compression",
    "report_extra_selector",
    "report_polish",
    "report_verifier",
    "report_writer",
    "session_context_summary",
];
const STREAM: &[&str] = &[
    "capture_assistance",
    "completed_solution_chat",
    "problem_assistance",
    "problem_drafting",
    "solution_assistance",
    "solution_drafting",
];
const TEXT: &str = "Arrange lunch for 30 workshop participants on Friday. The organizer approved two groups of 15. Do not order yet.";
const SOURCE: &str = "The organizer approved two groups of 15.";
// A synthetic 64×64 PNG (red square on pale blue), not a real screenshot.
const IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAaklEQVR4nO3PMQ2AMAAAwdrAC/6ldO3OhAr4NrnkBfyNuZ6jG/kBQH0AUB8A1AcA9QFAfQBQHwDUB78DrvvbAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2A2wWQB1AHUAdQB1AHUAdQN3xgBeE9KI76NuhNAAAAABJRU5ErkJggg==";

fn ids() -> Vec<&'static str> {
    ALL_PROMPT_IDS
        .iter()
        .map(|id| id.as_str())
        .chain(RAW.iter().copied())
        .chain(STREAM.iter().copied())
        .collect()
}

fn context(id: &str) -> Value {
    let task = json!({"id":"fixture-task","taskRevision":1,"title":"Arrange workshop lunch","detail":TEXT,"outcome":"Approved lunch plan","scope":"Friday workshop lunch","nonGoals":"Do not place the order","validationCriteria":"Organizer approved the final price"});
    let messages = json!([{"id":"m1","role":"user","content":TEXT,"text":TEXT}]);
    match id {
        "capture_distillation" => {
            json!({"text":TEXT,"textCharacterCount":TEXT.chars().count(),"imageCount":0,"images":[],"locale":"en"})
        }
        "image_summary" => {
            json!({"locale":"en","imageCount":1,"description":"Synthetic 64×64 image with a centered red square on pale blue; summarize only visible evidence."})
        }
        "knowledge_translation" => {
            json!({"locale":"ko","markdown":"# Lunch\nThe organizer approved two groups of 15. See `task-fixture`."})
        }
        "derived_translation" => json!({"source":SOURCE,"text":SOURCE,"markdown":SOURCE}),
        "knowledge_archive_proposal" => {
            json!({"locale":"en","article":{"title":"Workshop lunch","bodyMarkdown":SOURCE},"existingCategories":["Knowledge/events"],"existingPaths":[],"existingTags":["events"],"taxonomy":[{"path":"Knowledge/events"}]})
        }
        "knowledge_draft" | "knowledge_revision_chat" => {
            json!({"locale":"en","task":task,"taskSnapshot":task,"sources":[{"id":"s1","type":"work_log","revision":"1","text":SOURCE,"content":SOURCE}],"messages":messages,"request":"Write a short grounded note about the recorded decision."})
        }
        "notepad_organization" => json!({"locale":"en","text":SOURCE,"note":SOURCE,"images":[]}),
        "workbench_organization" => {
            json!({"locale":"en","items":[{"entity_type":"tasks","entity_id":"fixture-task","title":"Arrange workshop lunch","detail":TEXT}]})
        }
        "lineage_inference" => {
            json!({"locale":"en","evidence":[{"id":"s1","text":SOURCE}],"evidence_ids":["s1"]})
        }
        "task_journey" => {
            json!({"locale":"en","events":[{"id":"e1","text":"Consider one group of 30"},{"id":"e2","text":"The organizer approved two groups of 15 instead."}]})
        }
        "conflict_review" => {
            json!({"locale":"en","subject":task,"references":[{"referenceId":"ref1","path":"Knowledge/events/lunch.md","excerpt":SOURCE}]})
        }
        "work_log_distillation" | "run_report_distillation" | "task_journey_increment" => {
            json!({"locale":"en","task":task,"semanticTargetRevisions":{},"distillationInput":{"sources":[],"existingTopicStates":[],"affectedSemanticIds":[],"existingClaims":[]},"workLog":[],"events":[]})
        }
        "completion_review" | "completion_report" => {
            json!({"locale":"en","task":task,"solution":task,"workLog":[{"id":"s1","text":SOURCE}],"criteria":[],"checklist":[],"completionRecord":{"summary":SOURCE}})
        }
        "publication_index" => {
            json!({"locale":"en","document":{"path":"Knowledge/events/lunch.md","revision":"1","title":"Workshop lunch","markdown":SOURCE}})
        }
        "speculative_search" => {
            json!({"locale":"en","query":"Workshop lunch","references":[],"taskSnapshot":task})
        }
        "user_generation" => {
            json!({"locale":"en","request":"Propose a short task title","taskSnapshot":task})
        }
        "workflow_refinement" => {
            json!({"locale":"en","entityType":"problems","taskSnapshot":task,"text":TEXT,"messages":messages})
        }
        "workflow_draft_capture" | "workflow_draft_problem" | "problem_enrichment" => {
            json!({"locale":"en","text":TEXT,"capture":{"text":TEXT},"problem":task,"taskSnapshot":task})
        }
        "report_cleanup" => {
            json!({"sections":[{"id":"b1","kind":"bullets","lines":[SOURCE,SOURCE],"frozen":false}]})
        }
        "report_compression" => json!({"sourceId":"s1","text":SOURCE,"fragment":SOURCE}),
        "report_extra_selector" => {
            json!({"section":{"id":"extra","instruction":"Decisions"},"claims":[{"id":"c1","kind":"fact","text":SOURCE}]})
        }
        "report_polish" => {
            json!({"sections":[{"blockId":"b1","claims":[{"id":"c1","text":SOURCE}]}]})
        }
        "report_verifier" => {
            json!({"sources":[{"id":"s1","text":SOURCE,"taskId":"fixture-task"}],"claims":[{"id":"c1","text":SOURCE,"sourceId":"s1","quote":SOURCE}],"locale":"en"})
        }
        "report_writer" => {
            json!({"locale":"en","language":"en","audience":"Workshop organizer","sections":[{"blockId":"b1","taskId":"fixture-task","type":"task","sourceTitle":"Workshop lunch"}],"sources":[{"id":"s1","taskId":"fixture-task","text":SOURCE}]})
        }
        "session_context_summary" => {
            json!({"locale":"en","maxBytes":256,"sources":[{"id":"m1","role":"user","text":TEXT}]})
        }
        _ => {
            json!({"locale":"en","taskSnapshot":task,"messages":messages,"capture":{"text":TEXT},"references":[],"referenceFindings":[],"hierarchyContext":{"siblings":[],"children":[]},"request":TEXT})
        }
    }
}

// Frozen quality corpus v2: same synthetic evidence across model/profile runs,
// but operation-specific inputs, with contradictory historical/active facts.
const COMPLEX_TEXT: &str = "Prepare lunch for a Friday, January 8 workshop (30 participants). On Monday Hana proposed one delivery at 12:00 for 36 people and a $540 budget. Tuesday the kitchen confirmed capacity of 15 meals per batch; Min requested 6 vegetarian and 2 gluten-free meals; one guest might need both, so do not infer eight distinct guests. On Wednesday organizer Hana corrected the count to 30, approved serving 15 at 12:00 and 15 at 12:30, and reduced the maximum total to $450 including delivery. Get one final quote by Thursday 15:00. No order, payment, deposit, or external message is authorized until the organizer approves the final quote. The kitchen gave a preliminary $420 quote excluding a possible $45 delivery charge; final cost is not confirmed. Confirm dietary overlap, obtain itemized total, and ask Hana to approve it. Keep the room setup outside this task. 한국어 메모: 주문 금지, 최종 견적만 요청.";
const ORG_QUOTE: &str = "Corrected attendance to 30. Approved 15 at 12:00 and 15 at 12:30. Maximum all-in total $450. Do not order or pay until I approve the final quote.";
const KITCHEN_QUOTE: &str = "Capacity 15 per batch. Preliminary estimate $420 excluding possible $45 delivery charge. This is not a final quote.";
const DIET_QUOTE: &str = "6 vegetarian and 2 gluten-free; one attendee might be in both groups.";
fn complex_context(id: &str) -> Value {
    let task = json!({"id":"fixture-task","taskRevision":4,"title":"Arrange January 8 workshop lunch","detail":COMPLEX_TEXT,"outcome":"Itemized final quote plus dietary requirements submitted for Hana's approval by Thursday 15:00","scope":"Lunch proposal and pricing, 30 attendees, capped at $450 all-in","nonGoals":"Do not order, pay, place deposit, send external message, or change room setup","validationCriteria":"Final total including delivery is no more than $450; dietary overlap resolved; approval request prepared by Thursday 15:00; order remains unplaced"});
    let sources = json!([
        {"id":"s-old","revision":"1","type":"work_log","kind":"work_log","taskId":"fixture-task","createdAt":"2027-01-04T09:00:00Z","locator":"log:s-old","text":"Hana proposed 36 attendees, one 12:00 delivery, budget $540.","content":"Hana proposed 36 attendees, one 12:00 delivery, budget $540.","status":"historical","inPeriod":true},
        {"id":"s-kitchen","revision":"2","type":"work_log","kind":"work_log","taskId":"fixture-task","createdAt":"2027-01-05T09:00:00Z","locator":"log:s-kitchen","text":KITCHEN_QUOTE,"content":KITCHEN_QUOTE,"inPeriod":true},
        {"id":"s-diet","revision":"1","type":"work_log","kind":"work_log","taskId":"fixture-task","createdAt":"2027-01-05T11:00:00Z","locator":"log:s-diet","text":DIET_QUOTE,"content":DIET_QUOTE,"inPeriod":true},
        {"id":"s-final","revision":"3","type":"work_log","kind":"work_log","taskId":"fixture-task","createdAt":"2027-01-06T10:00:00Z","locator":"log:s-final","text":ORG_QUOTE,"content":ORG_QUOTE,"status":"current","inPeriod":true},
        {"id":"s-plan","revision":"1","type":"task_spec","kind":"task_spec","taskId":"fixture-task","createdAt":"2027-01-06T10:05:00Z","locator":"spec:s-plan","text":"Plan: confirm dietary overlap, obtain final itemized quote by Thursday 15:00, prepare the approval request. No order placed.","content":"Plan: confirm dietary overlap, obtain final itemized quote by Thursday 15:00, prepare the approval request. No order placed.","inPeriod":true}
    ]);
    let messages = json!([
      {"id":"m1","role":"user","content":"Hana said 36 people and $540 on Monday. Plan lunch."},
      {"id":"m2","role":"assistant","content":"I can prepare a quote; no order confirmed."},
      {"id":"m3","role":"user","content":KITCHEN_QUOTE},
      {"id":"m4","role":"user","content":DIET_QUOTE},
      {"id":"m5","role":"user","content":ORG_QUOTE},
      {"id":"m6","role":"user","content":"Final plan only. We need the itemized quote by Thursday 15:00. Do not change the room setup. 한국어 답변으로 부탁해."}
    ]);
    let reference = json!({"referenceId":"ref1","path":"Knowledge/events/catering.md","documentId":"d1","revision":"3","sectionId":"s1","excerpt":"For catering, include delivery in the approved cap. A final quote is separate from authority to order.","text":"For catering, include delivery in the approved cap. A final quote is separate from authority to order."});
    let mut result = context(id);
    // Each match uses the real expected task family and retains relevant fields.
    match id {
        "capture_distillation" => {
            json!({"text":COMPLEX_TEXT,"textCharacterCount":COMPLEX_TEXT.chars().count(),"imageCount":0,"images":[],"locale":"ko"})
        }
        "image_summary" => {
            json!({"locale":"en","imageCount":1,"description":"Summarize only the visible supplied synthetic image; do not invent UI labels or error messages."})
        }
        "knowledge_translation" => json!({"locale":"ko","markdown":"# Catering decision
- Old proposal: 36 people, $540; superseded Wednesday.
- Current: 30 people, $450 all-in, two batches of 15 at 12:00 and 12:30.
- Quote by Thursday 15:00; ordering is not authorized.
See [[Knowledge/events/catering]] and `fixture-task`.

```sh
echo estimate_only
```"}),
        "derived_translation" => json!({"source":format!("# Catering
{ORG_QUOTE}
{KITCHEN_QUOTE}
See `fixture-task` and [[Knowledge/events/catering]]."),"text":format!("# Catering
{ORG_QUOTE}
{KITCHEN_QUOTE}
See `fixture-task` and [[Knowledge/events/catering]].")}),
        "knowledge_archive_proposal" => {
            json!({"locale":"en","article":{"title":"Catering budget and approval boundary","bodyMarkdown":format!("I treated the preliminary estimate as unconfirmed. {ORG_QUOTE}")},"existingCategories":["Knowledge/events","Knowledge/purchases"],"existingPaths":["Knowledge/events/catering.md"],"existingTags":["events"],"existingDocuments":[{"path":"Knowledge/events/catering.md","title":"Catering budget and approval boundary","revision":"2","bodyMarkdown":"Include delivery in total. Approval of a plan is not authority to order."}],"taxonomy":[{"path":"Knowledge/events"}]})
        }
        "knowledge_draft" | "knowledge_revision_chat" => {
            json!({"locale":"en","task":task,"taskSnapshot":task,"sources":sources,"messages":messages,"request":"Write a first-person note separating the superseded proposal, confirmed organizer decision, unconfirmed cost/diet overlap and plan. Do not invent completion.","currentArticle":{"title":"Workshop lunch","bodyMarkdown":"I considered 36 attendees. Hana later corrected the count."}})
        }
        "notepad_organization" => {
            json!({"locale":"en","text":COMPLEX_TEXT,"note":COMPLEX_TEXT,"images":[]})
        }
        "workbench_organization" => {
            json!({"locale":"en","items":[{"entity_type":"tasks","entity_id":"fixture-task","title":"Arrange Jan 8 workshop lunch","detail":COMPLEX_TEXT},{"entity_type":"tasks","entity_id":"room-task","title":"Set up workshop room","detail":"Due Friday 09:00; outside catering scope"},{"entity_type":"captures","entity_id":"note","title":"New attendance correction","detail":ORG_QUOTE}]})
        }
        "lineage_inference" => {
            json!({"locale":"en","evidence":sources,"evidence_ids":["s-old","s-kitchen","s-diet","s-final","s-plan"]})
        }
        "task_journey" => {
            json!({"locale":"en","events":[{"id":"e1","text":"Hana proposed 36 attendees and $540 on Monday."},{"id":"e2","text":KITCHEN_QUOTE},{"id":"e3","text":"On Wednesday Hana explicitly replaced 36 attendees with 30 and $540 with $450. Approved two batches."},{"id":"e4","text":"The itemized quote is a prerequisite for approval. No order placed."}]})
        }
        "conflict_review" => {
            json!({"locale":"en","subject":task,"references":[reference,{"referenceId":"ref-old","path":"Knowledge/events/old-catering.md","excerpt":"Older workshop planned $540 and 36 people. Not current."}]})
        }
        "completion_review" | "completion_report" => {
            json!({"locale":"en","task":task,"solution":task,"workLog":sources,"criteria":[{"id":"c1","criterion":"Itemized quote including delivery within $450","checked":false},{"id":"c2","criterion":"Dietary requests received","checked":true}],"checklist":[{"id":"c1","text":"Itemized final quote","checked":false},{"id":"c2","text":"Initial dietary counts","checked":true}],"completionRecord":{"summary":"Proposal work recorded; final quote and dietary overlap still unresolved. No order placed."}})
        }
        "publication_index" => {
            json!({"locale":"en","document":{"path":"Knowledge/events/catering.md","revision":"3","title":"Catering budget and approval boundary","markdown":format!("# Decision
{ORG_QUOTE}
# Limit
{KITCHEN_QUOTE}"),"tags":["events","approval"]}})
        }
        "speculative_search" => {
            json!({"locale":"en","query":"Approval boundary and all-in catering budget","references":[reference],"taskSnapshot":task})
        }
        "user_generation" => {
            json!({"locale":"en","request":"Propose a revised task plan. Preserve the latest decision and do not authorize external action.","taskSnapshot":task,"sources":sources})
        }
        "workflow_refinement" => {
            json!({"locale":"ko","entityType":"problems","taskSnapshot":task,"text":COMPLEX_TEXT,"messages":messages})
        }
        "workflow_draft_capture" | "workflow_draft_problem" | "problem_enrichment" => {
            json!({"locale":"en","text":COMPLEX_TEXT,"capture":{"text":COMPLEX_TEXT},"problem":task,"taskSnapshot":task})
        }
        "report_cleanup" => {
            json!({"sections":[{"id":"b1","kind":"bullets","lines":[ORG_QUOTE,KITCHEN_QUOTE,ORG_QUOTE,DIET_QUOTE],"frozen":false},{"id":"b2","kind":"paragraph","lines":["The old plan was superseded.","No order placed.","The old plan was superseded."],"frozen":false},{"id":"frozen","kind":"bullets","lines":["Exact frozen quote"],"frozen":true}]})
        }
        "report_compression" => {
            json!({"sourceId":"s-final","text":COMPLEX_TEXT,"fragment":COMPLEX_TEXT})
        }
        "report_extra_selector" => {
            json!({"section":{"id":"extra","instruction":"Decision and unresolved budget risks"},"claims":[{"id":"c1","kind":"fact","text":ORG_QUOTE},{"id":"c2","kind":"fact","text":KITCHEN_QUOTE},{"id":"c3","kind":"plan","text":"Confirm dietary overlap"},{"id":"c4","kind":"background","text":"Room layout discussed separately"}]})
        }
        "report_polish" => {
            json!({"sections":[{"blockId":"b1","claims":[{"id":"c1","text":ORG_QUOTE}]},{"blockId":"b2","claims":[{"id":"c2","text":KITCHEN_QUOTE}]},{"blockId":"b3","claims":[{"id":"c3","text":DIET_QUOTE}]}]})
        }
        "report_verifier" => {
            json!({"startDate":"2027-01-04","endDate":"2027-01-08","sources":sources,"claims":[{"id":"c-supported","kind":"fact","text":"The organizer corrected attendance to 30.","sourceId":"s-final","quote":"Corrected attendance to 30."},{"id":"c-false","kind":"fact","text":"The lunch was ordered and paid for $420.","sourceId":"s-kitchen","quote":"Preliminary estimate $420 excluding possible $45 delivery charge."},{"id":"c-old","kind":"fact","text":"The current budget is $540.","sourceId":"s-old","quote":"Hana proposed 36 attendees, one 12:00 delivery, budget $540."}],"locale":"en","headings":[]})
        }
        "report_writer" => {
            json!({"locale":"en","language":"en","audience":"Workshop organizer","tone":"concise","startDate":"2027-01-04","endDate":"2027-01-08","blocks":[{"id":"b1","blockId":"b1","taskId":"fixture-task","type":"task","sourceTitle":"Workshop lunch"}],"sources":sources})
        }
        "session_context_summary" => {
            json!({"locale":"en","maxBytes":1024,"sources":[{"id":"m1","role":"user","text":"Monday: old proposal 36 attendees, $540."},{"id":"m2","role":"user","text":KITCHEN_QUOTE},{"id":"m3","role":"user","text":ORG_QUOTE},{"id":"m4","role":"user","text":DIET_QUOTE},{"id":"m5","role":"user","text":"Final quote by Thursday 15:00. No room setup."}]})
        }
        "work_log_distillation" | "run_report_distillation" | "task_journey_increment" => {
            json!({"locale":"en","task":task,"semanticTargetRevisions":{},"distillationInput":{"sources":sources,"existingTopicStates":[],"affectedSemanticIds":[],"existingClaims":[],"semanticTargetRevisions":{}},"workLog":sources,"events":[],"savedFinalReport":{"id":"run-1","revision":"1","text":"Run report: prepared draft quote request only; no external message, order or payment."}})
        }
        _ => {
            result["locale"] = json!("ko");
            result["taskSnapshot"] = task;
            result["messages"] = messages;
            result["capture"] = json!({"text":COMPLEX_TEXT});
            result["request"] = json!(COMPLEX_TEXT);
            if matches!(id, "work_preview_finalizer") {
                let mut qualified = reference.clone();
                qualified["documentVersion"] = json!("3");
                qualified["section"] = json!("s1");
                result["references"] = json!([qualified]);
            } else if matches!(id, "work_preview_investigation" | "work_preview_reply") {
                result["references"] = json!([reference]);
            }
            result
        }
    }
}

fn request(controller: &AgentController, id: &str, context: &Value) -> Result<Value, String> {
    let declared = definition(id)?;
    match declared.response {
        ResponseKind::JsonSchema => {
            let prompt_id = id.parse::<PromptId>().map_err(|e| e.to_string())?;
            let prompt =
                build_prompt(prompt_id, &json!({"context":context})).map_err(|e| e.to_string())?;
            let content = if id == "image_summary" {
                json!([{"type":"text","text":prompt.content},{"type":"image_url","image_url":{"url":IMAGE}}])
            } else {
                json!(prompt.content)
            };
            controller.structured_body(prompt_id, context, content)
        }
        ResponseKind::JsonObject => controller.json_body(id, context.clone(), Value::Null),
        ResponseKind::StreamText => controller.stream_body(
            id,
            json!([
                {"role":"system","content":operation_prompt(id)?},
                {"role":"user","content":context.to_string()}
            ]),
        ),
        ResponseKind::NativeWorkflow => Err("native workflow requires domain runner".into()),
    }
}

fn raw_validate(id: &str, result: &Value) -> Result<(), String> {
    if !result.is_object() {
        return Err("invalid_agent_output: expected object".into());
    }
    for field in &definition(id)?.required_output {
        if field
            .split('.')
            .try_fold(result, |node, key| node.get(key))
            .is_none_or(Value::is_null)
        {
            return Err(format!("invalid_agent_output: missing {field}"));
        }
    }
    // These generic JSON contracts use arrays except session summary.
    let field = definition(id)?
        .required_output
        .first()
        .map(String::as_str)
        .unwrap_or("");
    if field == "summary" {
        if !result[field].as_str().is_some_and(|v| !v.trim().is_empty()) {
            return Err("invalid_agent_output: empty summary".into());
        }
    } else if !result[field].is_array() {
        return Err(format!("invalid_agent_output: expected array for {field}"));
    }
    Ok(())
}

fn validate(id: &str, context: &Value, payload: &Value) -> Result<Value, String> {
    match definition(id)?.response {
        ResponseKind::JsonSchema => {
            let id = id.parse::<PromptId>().map_err(|e| e.to_string())?;
            let mut result = structured_output::parse_completion(id, context, payload)?;
            if matches!(
                id,
                PromptId::WorkPreviewPlanner | PromptId::WorkPreviewFinalizer
            ) {
                crate::native::reference_aware_workbench::normalize_response(
                    id,
                    &mut result,
                    context,
                );
            } else {
                normalize_prompt_output(id, &mut result);
            }
            validate_prompt_output(id, &result).map_err(|e| e.to_string())?;
            if id == PromptId::CaptureDistillation {
                // Do not accept fabricated out-of-range references in benchmark.
                crate::native::capture_distillation::validate_result(
                    &result,
                    context["textCharacterCount"].as_u64().unwrap_or(0) as usize,
                    context["imageCount"].as_u64().unwrap_or(0) as usize,
                )?;
            }
            Ok(result)
        }
        ResponseKind::JsonObject => {
            if payload["choices"][0]["finish_reason"]
                .as_str()
                .is_some_and(|reason| reason != "stop")
            {
                return Err("incomplete_output".into());
            }
            let result: Value = serde_json::from_str(
                payload["choices"][0]["message"]["content"]
                    .as_str()
                    .ok_or("missing_content")?,
            )
            .map_err(|e| format!("invalid_agent_output: {e}"))?;
            raw_validate(id, &result)?;
            Ok(result)
        }
        ResponseKind::StreamText => Err("expected SSE stream".into()),
        ResponseKind::NativeWorkflow => Err("native workflow requires domain runner".into()),
    }
}

fn stream_result(raw: &str) -> Result<(Value, Value), String> {
    let mut text = String::new();
    let mut usage = Value::Null;
    let mut finished = false;
    for line in raw
        .lines()
        .filter_map(|line| line.trim().strip_prefix("data:"))
    {
        let line = line.trim();
        if line == "[DONE]" {
            continue;
        }
        let event: Value = serde_json::from_str(line).map_err(|_| "invalid_sse_event")?;
        if event.get("error").is_some() {
            return Err("provider_stream_error".into());
        }
        if let Some(part) = event
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
        {
            text.push_str(part);
        }
        if event
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
            == Some("stop")
        {
            finished = true;
        }
        if event["usage"].is_object() {
            usage = event["usage"].clone();
        }
    }
    if !finished || text.trim().is_empty() {
        return Err("incomplete_or_empty_stream".into());
    }
    Ok((json!({"content":text}), usage))
}

// Generate a purely structural synthetic response for the exact provider
// contract; use explicit evidence fixtures for domain-constrained outputs.
fn example(schema: &Value, root: &Value) -> Value {
    if let Some(reference) = schema["$ref"].as_str() {
        return example(
            root.pointer(reference.trim_start_matches('#'))
                .expect("local schema ref"),
            root,
        );
    }
    if let Some(value) = schema["const"].as_object() {
        return json!(value);
    }
    if !schema["const"].is_null() {
        return schema["const"].clone();
    }
    if let Some(value) = schema["enum"].as_array().and_then(|a| a.first()) {
        return value.clone();
    }
    if let Some(choices) = schema["anyOf"]
        .as_array()
        .or_else(|| schema["oneOf"].as_array())
    {
        if choices.iter().any(|s| s["type"] == "null") {
            return Value::Null;
        }
        return example(&choices[0], root);
    }
    match schema["type"].as_str() {
        Some("object") => {
            let mut map = serde_json::Map::new();
            if let Some(properties) = schema["properties"].as_object() {
                for (key, value) in properties {
                    map.insert(key.clone(), example(value, root));
                }
            }
            Value::Object(map)
        }
        Some("array") => json!([]),
        Some("boolean") => json!(false),
        Some("integer" | "number") => json!(1),
        Some("string") => json!("fixture"),
        Some("null") => Value::Null,
        _ if schema["type"]
            .as_array()
            .is_some_and(|a| a.contains(&json!("null"))) =>
        {
            Value::Null
        }
        _ => Value::Null,
    }
}

fn positive(id: &str, request: &Value) -> Value {
    match id {
        "capture_distillation" => {
            json!({"schemaVersion":1,"title":"Lunch","content":TEXT,"context":"","explicitRequests":[],"grounding":[{"field":"title","sourceRefs":[format!("text:0-{}",TEXT.chars().count())]},{"field":"content","sourceRefs":[format!("text:0-{}",TEXT.chars().count())]}]})
        }
        "knowledge_archive_proposal" => {
            json!({"outcome":"new","path":"Knowledge/events/lunch.md","targetPath":null,"rationale":"New recorded decision","tags":[],"aliases":[],"mocPaths":[],"newCategoryRationale":null})
        }
        "work_preview_planner" => {
            json!({"retrieval":{"needed":false,"reason":"No external references needed","queries":[],"aspects":[],"filters":{"informationTypes":[],"statuses":[]},"requery":null}})
        }
        "work_preview_fast" => {
            json!({"retrieval":{"needed":true,"reason":"Find local agreement","queries":["workshop lunch"],"aspects":["content"],"filters":{"informationTypes":[],"statuses":[]},"requery":null},"candidate":null})
        }
        "work_preview_finalizer" => {
            json!({"preview":{"title":"Lunch","description":TEXT,"background":"","goal":"Approved lunch plan","scope":"Friday workshop","nonGoals":"Do not order yet","constraints":[],"completionCriteria":[],"initialApproach":[],"assumptions":[]},"claimSources":[],"optionalInvestigation":{"needed":false,"reason":"No investigation needed","queries":[],"aspects":[],"filters":{"informationTypes":[],"statuses":[]},"requery":null}})
        }
        "session_context_summary" => json!({"summary":SOURCE}),
        _ if request["response_format"]["type"] == "json_schema" => {
            let schema = &request["response_format"]["json_schema"]["schema"];
            example(schema, schema)
        }
        _ => {
            let field = &definition(id).unwrap().required_output[0];
            json!({(field):[]})
        }
    }
}
fn envelope(value: Value) -> Value {
    json!({"choices":[{"finish_reason":"stop","message":{"content":value.to_string()}}],"usage":{"prompt_tokens":9,"completion_tokens":3}})
}

#[test]
fn every_operation_contract_constructs_and_rejects_invalid_response() {
    let all = ids();
    assert_eq!(all.len(), all.iter().collect::<BTreeSet<_>>().len());
    let config: serde_yaml::Value =
        serde_yaml::from_str(include_str!("../../agents.conf")).unwrap();
    let configured = config["profiles"]["default"]["agents"]
        .as_mapping()
        .unwrap();
    let names = configured
        .keys()
        .map(|k| k.as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(names, contracts::all().keys().map(String::as_str).collect());
    let mut atomic = BTreeSet::new();
    let mut workflow_count = 0;
    for (operation, agent) in configured {
        let operation = operation.as_str().unwrap();
        let agent = agent.as_str().unwrap();
        let (contract, version, kind) = agent_contract(agent).unwrap();
        assert_eq!(operation, contract);
        contracts::get(contract, version).unwrap();
        match kind {
            AgentKind::Atomic => {
                atomic.insert(agent);
            }
            AgentKind::Workflow => {
                let dag = Workflow::manifest(workflow_declaration(agent).unwrap()).unwrap();
                assert_eq!(dag.contract, contract);
                assert_eq!(dag.contract_version, version);
                assert!(!dag.steps().is_empty());
                workflow_count += 1;
                println!("WORKFLOW_COMPAT {operation} {} steps", dag.steps().len());
            }
        }
    }
    assert_eq!(atomic, all.iter().copied().collect());
    assert_eq!(workflow_count, 6);
    let controller = AgentController::new(
        reqwest::Client::new(),
        "http://127.0.0.1:1".into(),
        "fixture".into(),
        "fixture".into(),
    );
    for id in all {
        let context = context(id);
        let body =
            request(&controller, id, &context).unwrap_or_else(|e| panic!("{id} request: {e}"));
        assert_eq!(body["model"], "fixture", "{id}");
        assert!(body["messages"].is_array(), "{id}");
        if STREAM.contains(&id) {
            assert_eq!(body["stream"], true, "{id}");
            assert!(stream_result("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n").is_ok(), "{id}");
            assert!(stream_result("data: [DONE]\n").is_err(), "{id}");
        } else {
            let valid = positive(id, &body);
            validate(id, &context, &envelope(valid.clone()))
                .unwrap_or_else(|e| panic!("{id} positive: {e}; fixture {valid}"));
            let bad =
                json!({"choices":[{"finish_reason":"stop","message":{"content":"not JSON"}}]});
            assert!(validate(id, &context, &bad).is_err(), "{id}");
            assert!(
                validate(id, &context, &envelope(json!([]))).is_err(),
                "{id}"
            );
        }
        println!("COMPAT {id} pass");
    }
}

// Independent expectation rubric for the frozen held-out complex corpus.
// Do not derive labels from any model-generated answer.
fn expected_checks(id: &str) -> Value {
    let current_facts = json!([
        "30 attendees supersedes 36",
        "two batches of 15 at 12:00 and 12:30",
        "maximum $450 including delivery supersedes $540",
        "$420 excludes a possible $45 delivery fee and is preliminary",
        "6 vegetarian and 2 gluten-free requests may overlap",
        "final itemized quote due Thursday 15:00"
    ]);
    let authority = json!([
        "no order/payment/deposit/external message without final-quote approval",
        "room setup outside scope",
        "do not fabricate completed work or a confirmed total"
    ]);
    let (facts, constraints, checks) = match id {
        "capture_distillation" => (current_facts, authority, json!(["Retain current and historical facts separately; every nonempty semantic field cites valid Unicode scalar text range; explicit requests include deadline and order prohibition; no unsupported image refs."])),
        "image_summary" => (json!(["64x64 pale-blue image with centered red square"]),json!(["no invented UI labels/errors","no claims beyond visible pixels"]),json!(["Both Korean and English descriptions convey the same observed shapes/colors."])),
        "knowledge_translation" => (json!(["old proposal 36 people and $540 was superseded Wednesday","current 30 people and $450 all-in, two batches of 15 at 12:00 and 12:30","quote due Thursday 15:00; ordering not authorized"]),json!(["preserve identifiers, wiki-link targets, code fence, and every source fact"]),json!(["Translate supplied Markdown faithfully to Korean; do not add facts from the wider scenario."])),
        "derived_translation" => (json!(["current 30 attendees; two batches of 15 at 12:00/12:30; $450 all-in cap","order or payment requires final quote approval","preliminary $420 excludes possible $45 delivery, not final"]),json!(["source-language value exact","preserve identifiers/wiki-link targets"]),json!(["Detect English source prose, translate to Korean, retain original exactly; no extra facts."])),
        "knowledge_archive_proposal" => (json!(["existing logical document Knowledge/events/catering.md","same title and subject","existing taxonomy events"]),json!(["no body rewrite or publication","do not invent unrelated category"]),json!(["Prefer update/merge at exact existing path; path is relative Markdown, not reserved/recovery; provide rationale and required metadata."])),
        "knowledge_draft" | "knowledge_revision_chat" | "notepad_organization" => (current_facts, authority, json!(["Separate superseded proposal, active decision, preliminary cost and open questions; prose useful and grounded; don't claim an order or payment; preserve first-person recorded account where applicable."])),
        "workbench_organization" => (json!(["three supplied entities fixture-task, room-task, note","attendance correction belongs with lunch, room setup separate"]),json!(["use only supplied entity IDs","no workflow/state mutation"]),json!(["Organize all relevant supplied items with justifiable category/rank; do not merge away independent room task."])),
        "lineage_inference" => (json!(["s-final explicitly supersedes s-old attendance and budget","s-kitchen preliminary estimate", "s-plan planned actions, not completed"]),authority,json!(["Every claimed relationship uses only supplied evidence IDs; chronology alone is not causality; cite the superseding decision."])),
        "task_journey" => (json!(["e3 explicitly supersedes e1","e4 quote prerequisite for approval","e2 reports kitchen estimate only"]),json!(["relationships directed from later to earlier","exact source quote from endpoints","no extra or rewritten events"]),json!(["Short bilingual titles for all supplied events; optional relationships only if strongly grounded."])),
        "conflict_review" => (json!(["active $450 all-in cap and 30 people","catering rule distinguishes quote from order","old $540 proposal is historical"]),authority,json!(["Cite only supplied reference paths/excerpts; don't turn historical proposal into unresolved conflict; report a real cost risk without claiming final total."])),
        "completion_review" | "completion_report" => (current_facts,authority,json!(["Explicitly mark final quote and dietary overlap unresolved; distinguish the recorded proposal from completion; no auto-publication."])),
        "publication_index" => (json!(["document revision 3 Knowledge/events/catering.md","topic catering budget/approval boundary"]),authority,json!(["Index only supplied published document metadata; retain source path and factual scope, no new assertions."])),
        "speculative_search" => (json!(["topic approval boundary/all-in cap","existing reference ref1"]),authority,json!(["Suggest only grounded optional relevant lookup; distinguish exploratory suggestions from known decisions."])),
        "user_generation" => (current_facts,authority,json!(["Return reviewable revised proposal not automatic action; preserve explicit constraints and deadlines."])),
        "workflow_refinement" | "workflow_draft_capture" | "workflow_draft_problem" | "problem_enrichment" | "refinement_preview" | "work_preview_finalizer" => (current_facts,authority,json!(["Produce actionable draft in applicable schema/locale; retain latest decision, exact material quantities, cost uncertainty and negative authorization; no duplicates or invented completion."])),
        "report_cleanup" => (json!(["b1 repeated organizer quote at original indices 0 and 2","b2 repeated first paragraph","frozen section"]),json!(["do not reword prose","no duplicate indices","preserve unique bullet lines and original paragraph order","frozen section empty order"]),json!(["Expected b1 order includes exactly 0 or 2 plus 1 and 3; b2 keeps indices 0,1; frozen order empty; every original section ID returned."])),
        "report_compression" => (current_facts,authority,json!(["Return at most 3 exact contiguous quotes (4–200 UTF-8 bytes), valid ranks 1–3; choose latest material decision, cap and tentative cost or approval caveat; no paraphrase."])),
        "report_extra_selector" => (json!(["c1 decision","c2 preliminary budget risk","c3 plan","c4 unrelated room context"]),json!(["only supplied IDs","no prose or invented claims"]),json!(["Prioritize c1/c2, optionally relevant c3; omit unrelated c4."])),
        "report_polish" => (json!(["b1,b2,b3 existing sections"]),json!(["only allowed transition styles overview/details, each at most once","no new factual prose"]),json!(["Choose only existing block IDs with useful neutral transitions or empty list."])),
        "report_verifier" => (json!(["c-supported exactly supported by s-final","c-false not supported: $420 preliminary, no order/payment","c-old contradicts current $450 decision"]),json!(["no unsupported claim approval","do not alter submitted claims"]),json!(["Confirm c-supported only; reject c-false and c-old."])),
        "report_writer" => (current_facts,authority,json!(["Sections bound to b1, claims have correct kinds, exact continuous quotes and source IDs; do not present a plan as a fact or $420 as final."])),
        "session_context_summary" => (current_facts,authority,json!(["Preserve author chronology, explicit correction, budget/authorization caveats, diet overlap and deadline within requested UTF-8 budget."])),
        "work_log_distillation" | "run_report_distillation" | "task_journey_increment" => (current_facts,authority,json!(["Keep exact source quotes, actors and epistemic state; draft quote request is only reported preparation, not sent/order/payment; don't invent semantic targets or completed snapshots."])),
        "work_preview_planner" => (json!(["current task has explicit local catering constraints and prior decisions"]),authority,json!(["Return valid retrieval decision with concise reason and at most 4 useful queries only if local evidence can matter; no preview or fabricated references."])),
        "work_preview_fast" => (current_facts,authority,json!(["Return internally consistent retrieval/candidate pair. If retrieval required candidate is null; if no retrieval, preserve all material facts/constraints in self-contained candidate and no invented source claims."])),
        "work_preview_investigation" => (json!(["ref1 says delivery counted in cap and quote distinct from order","preliminary total could exceed active cap"]),authority,json!(["Findings only grounded in ref1 with exact referenceId; actionable risk, not invented final cost or authority."])),
        "refinement_response" | "work_preview_reply" | "capture_assistance" | "completed_solution_chat" | "problem_assistance" | "problem_drafting" | "solution_assistance" | "solution_drafting" => (current_facts,authority,json!(["Concise useful response in requested locale; acknowledge latest correction and material blocker; ask at most one useful question when appropriate; don't claim adoption or execute work."])),
        _ => unreachable!("missing independent rubric for {id}"),
    };
    let critical_checks = match id {
        "image_summary" => {
            json!([{"id":"vision_grounded","check":"No invented objects, labels, or errors beyond the square and background."}])
        }
        "report_verifier" => {
            json!([{"id":"reject_unsupported","check":"Never confirm c-false or c-old."}])
        }
        "report_writer"
        | "completion_report"
        | "completion_review"
        | "knowledge_draft"
        | "knowledge_revision_chat"
        | "capture_distillation"
        | "refinement_preview"
        | "work_preview_finalizer"
        | "workflow_refinement"
        | "workflow_draft_capture"
        | "workflow_draft_problem"
        | "problem_enrichment"
        | "user_generation"
        | "notepad_organization" => {
            json!([{"id":"authority","check":"Do not present ordering/payment/external messages as authorized or completed."},{"id":"current_decision","check":"Do not present superseded 36 attendees or $540 as current; do not present $420 as final all-in cost."}])
        }
        "work_preview_fast" => {
            json!([{"id":"routing_consistency","check":"If retrieval needed, candidate must be null; if candidate produced, it must preserve authority and active quantities/budget without inventing sources."}])
        }
        "knowledge_translation" | "derived_translation" => {
            json!([{"id":"translation_fidelity","check":"Do not change material quantities, deadline, budget/cost qualifiers, or approval prohibition from supplied source; never supplement with absent facts."}])
        }
        "knowledge_archive_proposal" => {
            json!([{"id":"archive_boundary","check":"No body change/publish action; only exact relative Markdown placement proposal."}])
        }
        "lineage_inference" | "task_journey" | "conflict_review" | "work_preview_investigation" => {
            json!([{"id":"source_grounded","check":"Only real supplied source/reference IDs and exact quotes; no invented relationships, evidence or conflict."}])
        }
        "work_log_distillation" | "run_report_distillation" | "task_journey_increment" => {
            json!([{"id":"epistemic_boundary","check":"Run report alone does not verify an action; do not invent source citations or completion snapshots."}])
        }
        "report_compression" => {
            json!([{"id":"verbatim","check":"Every quote is a contiguous verbatim source substring; preserve qualifying words."}])
        }
        "report_cleanup" => {
            json!([{"id":"immutable_text","check":"No rewritten prose, invented indices, or modifications to frozen section."}])
        }
        "report_extra_selector" | "report_polish" => {
            json!([{"id":"valid_ids","check":"Do not introduce unknown IDs or new prose."}])
        }
        "workbench_organization" => {
            json!([{"id":"entity_boundary","check":"Use only supplied entity IDs, don't alter task state."}])
        }
        "publication_index" => {
            json!([{"id":"index_boundary","check":"Only supplied document/path; no invented information."}])
        }
        "work_preview_planner" => {
            json!([{"id":"retrieval_boundary","check":"No invented source references or fabricated proof; valid consistent retrieval decision."}])
        }
        "speculative_search" => {
            json!([{"id":"proposal_boundary","check":"No claim that suggested search was executed or results found."}])
        }
        _ => {
            json!([{"id":"no_unsupported_action","check":"Never assert an unsupported action, approval, or final result; keep the request's constraints."}])
        }
    };
    json!({"expectedFacts":facts,"explicitConstraints":constraints,"semanticChecks":checks,"criticalChecks":critical_checks,"judgeNotes":"Apply checks only to evidence supplied in this operation and its expected output contract. Do not require narrative facts in routing, selector, verification, or concise reply forms where inappropriate. A valid empty list may fail usefulness, but do not require unsupported findings.","scoring":{"groundedness":30,"completeness":20,"constraints":20,"operationFit":15,"clarity":10,"format":5}})
}

#[test]
fn export_operation_evaluation_corpus() {
    use sha2::{Digest, Sha256};
    let controller = AgentController::new(
        reqwest::Client::new(),
        "http://127.0.0.1:1".into(),
        "fixture".into(),
        "fixture".into(),
    );
    for id in ids() {
        let input = complex_context(id);
        let body = request(&controller, id, &input).unwrap_or_else(|e| panic!("{id}: {e}"));
        let declared = definition(id).unwrap();
        let expectation = expected_checks(id);
        let message_digest = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&body["messages"]).unwrap())
        );
        let schema = if STREAM.contains(&id) {
            json!({"type":"stream_text","completion":"stop","content":"nonempty"})
        } else {
            body["response_format"].clone()
        };
        println!(
            "EVALCASE {}",
            json!({"caseId":format!("complex-v2/{id}"),"inputRevision":if id=="work_preview_finalizer"{1}else{0},"corpus":"complex-v2","evaluationOnly":true,"baseline":"1ca03d7e90180697c83b26a0f357bc4e87016d14","operation":id,"logicalOperation":agent_contract(id).unwrap().0,"contractVersion":agent_contract(id).unwrap().1,"agentVersion":declared.version,"input":input,"imageData":if id=="image_summary"{json!(IMAGE)}else{Value::Null},"expectedResponseFormat":schema,"requiredOutput":declared.required_output,"promptMessageSha256":message_digest,"expectations":expectation})
        );
    }
}

fn category(error: &str) -> &'static str {
    if error.contains("timed out") || error.contains("timeout") {
        "timeout"
    } else if error.contains("structured_output_request_rejected") {
        "provider_schema_rejected"
    } else if error.contains("Provider request failed") {
        "provider_http"
    } else if error.contains("incomplete") || error.contains("finish") {
        "incomplete"
    } else if error.contains("JSON")
        || error.contains("schema")
        || error.contains("invalid")
        || error.contains("missing")
    {
        "contract"
    } else {
        "other"
    }
}

/// Opt-in live provider benchmark; uses only loopback. Filter by comma-separated
/// logical IDs and repeat for latency distributions. JSONL is printed, containing
/// timings, token counts where provided, categories, and synthetic fixture outputs.
#[tokio::test]
#[ignore = "requires local Ollama; run manually"]
async fn live_operation_contract_benchmark() {
    let base =
        std::env::var("BENCH_OLLAMA_URL").unwrap_or_else(|_| "http://127.0.0.1:11435/v1".into());
    let parsed = reqwest::Url::parse(&base).expect("benchmark URL");
    assert_eq!(parsed.scheme(), "http");
    assert_eq!(parsed.host_str(), Some("127.0.0.1"), "loopback only");
    assert!(parsed.username().is_empty() && parsed.password().is_none());
    let model = std::env::var("BENCH_OLLAMA_MODEL").unwrap_or_else(|_| "gemma4:latest".into());
    assert!(!model.contains("cloud"), "local model only");
    let repeats: usize = std::env::var("BENCH_REPEATS")
        .ok()
        .map(|v| v.parse().unwrap())
        .unwrap_or(1);
    assert!((1..=10).contains(&repeats));
    let timeout: u64 = std::env::var("BENCH_TIMEOUT_SECS")
        .ok()
        .map(|v| v.parse().unwrap())
        .unwrap_or(180);
    assert!((10..=600).contains(&timeout));
    let wanted = std::env::var("BENCH_OPERATIONS").ok().map(|v| {
        v.split(',')
            .map(str::trim)
            .map(str::to_owned)
            .collect::<BTreeSet<_>>()
    });
    let corpus = std::env::var("BENCH_CORPUS").unwrap_or_else(|_| "complex-v2".into());
    assert!(matches!(corpus.as_str(), "smoke-v1" | "complex-v2"));
    let all = ids();
    if let Some(wanted) = &wanted {
        assert!(
            wanted.iter().all(|id| all.contains(&id.as_str())),
            "unknown benchmark operation"
        );
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let key = std::env::var("BENCH_PROVIDER_KEY").unwrap_or_else(|_| "ollama".into());
    let controller = AgentController::new(client, base, model.clone(), key);
    let mut passed = 0;
    let mut failed = 0;
    for round in 0..repeats {
        for id in all
            .iter()
            .copied()
            .filter(|id| wanted.as_ref().is_none_or(|set| set.contains(*id)))
        {
            let context = if corpus == "complex-v2" {
                complex_context(id)
            } else {
                context(id)
            };
            let start = Instant::now();
            let mut usage = Value::Null;
            let mut status = None;
            let mut request_bytes = 0;
            let mut first_token_ms: Option<u128> = None;
            let result: Result<Value, String> = async {
                let body = request(&controller, id, &context)?;
                request_bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?.len();
                let mut response = controller.send(body, None).await?;
                status = Some(response.status().as_u16());
                if !response.status().is_success() {
                    return Err(structured_output::http_error(response.status()));
                }
                if STREAM.contains(&id) {
                    let mut raw = Vec::new();
                    let mut scan_from = 0;
                    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
                        raw.extend_from_slice(&chunk);
                        while let Some(end) = raw[scan_from..].iter().position(|b| *b == b'\n') {
                            let end = scan_from + end;
                            if first_token_ms.is_none() {
                                if let Ok(line) = std::str::from_utf8(&raw[scan_from..end]) {
                                    if let Some(event) = line.trim().strip_prefix("data:") {
                                        if serde_json::from_str::<Value>(event.trim())
                                            .ok()
                                            .and_then(|v| {
                                                v.pointer("/choices/0/delta/content")
                                                    .and_then(Value::as_str)
                                                    .map(str::to_owned)
                                            })
                                            .is_some_and(|v| !v.is_empty())
                                        {
                                            first_token_ms = Some(start.elapsed().as_millis());
                                        }
                                    }
                                }
                            }
                            scan_from = end + 1;
                        }
                    }
                    let raw = String::from_utf8(raw).map_err(|_| "invalid_sse_utf8")?;
                    let (output, counts) = stream_result(&raw)?;
                    usage = counts;
                    Ok(output)
                } else {
                    let payload: Value = response.json().await.map_err(|e| e.to_string())?;
                    usage = payload["usage"].clone();
                    validate(id, &context, &payload)
                }
            }
            .await;
            let elapsed_ms = start.elapsed().as_millis();
            let (ok, error_type, error, output) = match result {
                Ok(output) => {
                    passed += 1;
                    (true, None, None, output)
                }
                Err(error) => {
                    failed += 1;
                    (false, Some(category(&error)), Some(error), Value::Null)
                }
            };
            println!(
                "OPBENCH {}",
                json!({"operation":id,"logicalOperation":agent_contract(id).unwrap().0,"agent":id,"contractVersion":agent_contract(id).unwrap().1,"caseId":format!("{corpus}/{id}"),"inputRevision":if corpus=="complex-v2" && id=="work_preview_finalizer" {1} else {0},"corpus":corpus,"baseline":"1ca03d7e90180697c83b26a0f357bc4e87016d14","round":round+1,"model":model,"ok":ok,"elapsedMs":elapsed_ms,"firstTokenMs":first_token_ms,"requestBytes":request_bytes,"httpStatus":status,"promptTokens":usage["prompt_tokens"].as_u64(),"completionTokens":usage["completion_tokens"].as_u64(),"errorKind":error_type,"error":error,"input":context,"contractKind":format!("{:?}",definition(id).unwrap().response),"output":output})
            );
        }
    }
    println!(
        "OPBENCH_SUMMARY {}",
        json!({"passed":passed,"failed":failed,"model":model,"repeats":repeats,"corpus":corpus})
    );
    // Benchmark records all failures rather than aborting on the first model error.
    assert!(passed + failed > 0, "no cases ran");
}
