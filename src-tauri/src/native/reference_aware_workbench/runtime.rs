use super::super::{database, semantic::SemanticEngine, task_assistance as assistance, vault};
use super::*;
use crate::agents::{
    profiles::AgentRoutes, provider_json_with_images, provider_json_with_images_measured,
};
use crate::workflow_foundation::PromptId;
use rusqlite::{Connection, Transaction};
use std::collections::HashMap;

// Local, bounded normalization never invents a source or adds a provider request.
pub(crate) fn normalize_response(id: PromptId, value: &mut Value, context: &Value) {
    if !matches!(
        id,
        PromptId::WorkPreviewPlanner | PromptId::WorkPreviewFinalizer
    ) || !value.is_object()
    {
        return;
    }
    let mut diagnostics = Vec::<String>::new();
    let mut omitted = Vec::<String>::new();
    value.as_object_mut().unwrap().remove("generationStatus");
    value
        .as_object_mut()
        .unwrap()
        .remove("generationDiagnostics");
    value
        .as_object_mut()
        .unwrap()
        .remove("omittedPreviewFields");
    fn fill(v: &mut Value, key: &str, default: Value) -> bool {
        if let Some(o) = v.as_object_mut() {
            if !o.contains_key(key) {
                o.insert(key.into(), default);
                return true;
            }
        }
        false
    }
    fn normalize_intent(v: &mut Value, diagnostics: &mut Vec<String>, label: &str) {
        if !v.is_object() {
            return;
        }
        let missing_control =
            v.get("needed").is_none() || (v["needed"] == true && v.get("queries").is_none());
        if missing_control {
            diagnostics.push(format!(
                "{label}: retrieval decision incomplete; lookup skipped, evidence unchecked"
            ));
            // Validate supplied values before replacing the incomplete decision.
            if v.get("needed").is_some_and(|x| !x.is_boolean())
                || v.get("queries").is_some_and(|x| {
                    x.as_array()
                        .is_none_or(|a| a.iter().any(|q| !q.is_string()))
                })
            {
                return;
            }
            v["needed"] = json!(false);
            v["queries"] = json!([]);
        }
        if fill(v, "reason", json!("Reason not supplied")) {
            diagnostics.push(format!("{label}.reason omitted"));
        }
        for (k, d) in [
            ("queries", json!([])),
            ("aspects", json!([])),
            ("filters", json!({})),
            ("requery", Value::Null),
        ] {
            fill(v, k, d);
        }
    }
    if id == PromptId::WorkPreviewPlanner {
        // Preserve legacy field shape for validation; the provider parser discards it.
        fill(value, "preliminaryAssumptions", json!([]));
        if value.get("retrieval").is_none() {
            value["retrieval"] = json!({});
        }
        normalize_intent(&mut value["retrieval"], &mut diagnostics, "retrieval");
    } else {
        let session = &context["context"]["session"];
        let task = &session["taskSnapshot"];
        fill(value, "claimSources", json!([]));
        if let Some(p) = value.get_mut("preview").filter(|p| p.is_object()) {
            for (k, default) in [
                (
                    "title",
                    task["title"]
                        .as_str()
                        .or(p["description"].as_str())
                        .unwrap_or("")
                        .to_string(),
                ),
                (
                    "description",
                    task["detail"]
                        .as_str()
                        .or(task["title"].as_str())
                        .or(session["originalCapture"]["text"].as_str())
                        .unwrap_or("")
                        .to_string(),
                ),
                ("goal", task["outcome"].as_str().unwrap_or("").to_string()),
                ("background", String::new()),
                ("scope", task["scope"].as_str().unwrap_or("").to_string()),
                (
                    "nonGoals",
                    task["nonGoals"].as_str().unwrap_or("").to_string(),
                ),
            ] {
                if fill(p, k, json!(default)) {
                    omitted.push(k.into());
                }
            }
            for k in [
                "constraints",
                "completionCriteria",
                "initialApproach",
                "assumptions",
            ] {
                if fill(p, k, json!([])) {
                    omitted.push(k.into());
                }
            }
            if let Some(a) = p["assumptions"].as_array_mut() {
                for a in a {
                    if a["basis"] != "source" {
                        fill(a, "sourceClaimIds", json!([]));
                    }
                }
            }
        }
        fill(
            value,
            "optionalInvestigation",
            json!({"needed":false,"reason":"No optional investigation requested","queries":[],"aspects":[],"filters":{},"requery":null}),
        );
        normalize_intent(
            &mut value["optionalInvestigation"],
            &mut diagnostics,
            "optionalInvestigation",
        );
        if !omitted.is_empty() {
            diagnostics.push(format!(
                "Preview fields omitted: {}; existing Task values preserved",
                omitted.join(", ")
            ));
        }
        if context["planner"]["generationStatus"] == "partial" {
            diagnostics.push("Planner incomplete; reference coverage unchecked".into());
        }
    }
    value["generationStatus"] = json!(if diagnostics.is_empty() {
        "complete"
    } else {
        "partial"
    });
    value["generationDiagnostics"] = json!(diagnostics);
    value["omittedPreviewFields"] = json!(omitted);
}

fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("invalid_input: {key}"))
}
fn number(v: &Value, key: &str) -> Result<i64, String> {
    v[key]
        .as_i64()
        .ok_or_else(|| format!("invalid_input: {key}"))
}
fn list(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array()
        .filter(|a| a.len() <= 32)
        .ok_or_else(|| "invalid_preview: array".into())
}
fn keys(v: &Value, allowed: &[&str]) -> Result<(), String> {
    if v.as_object()
        .is_none_or(|o| o.keys().any(|k| !allowed.contains(&k.as_str())))
    {
        Err("invalid_preview: unknown fields".into())
    } else {
        Ok(())
    }
}
pub(crate) fn validate_planner_output(v: &Value) -> Result<(), String> {
    keys(
        v,
        &[
            "retrieval",
            "preliminaryAssumptions",
            "generationStatus",
            "generationDiagnostics",
            "omittedPreviewFields",
        ],
    )?;
    validate_planner(v)?;
    let Some(legacy) = v.get("preliminaryAssumptions") else {
        return Ok(());
    };
    let mut ids = std::collections::HashSet::new();
    for assumption in list(legacy)? {
        keys(assumption, &["id", "text", "basis"])?;
        if !ids.insert(string(assumption, "id")?)
            || string(assumption, "text")?.chars().take(12001).count() > 12000
            || !matches!(
                assumption["basis"].as_str(),
                Some("user_context" | "source" | "model_inference")
            )
        {
            return Err("invalid_preview: preliminary assumption".into());
        }
    }
    Ok(())
}
fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(crate) fn validate_output(v: &Value) -> Result<(), String> {
    keys(
        v,
        &[
            "preview",
            "claimSources",
            "optionalInvestigation",
            "generationStatus",
            "generationDiagnostics",
            "omittedPreviewFields",
        ],
    )?;
    let p = &v["preview"];
    keys(
        p,
        &[
            "title",
            "description",
            "background",
            "goal",
            "scope",
            "nonGoals",
            "constraints",
            "completionCriteria",
            "initialApproach",
            "assumptions",
        ],
    )?;
    required_fields(p)?;
    if let Some(title) = p.get("title") {
        let title = title
            .as_str()
            .ok_or("invalid_preview: title must be a string")?;
        if !v["omittedPreviewFields"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|k| k == "title"))
        {
            crate::domain::task::validate_title(title)?;
        }
    }
    for key in ["description", "goal"] {
        if p[key].as_str().is_some_and(|s| s.trim().is_empty())
            && !v["omittedPreviewFields"]
                .as_array()
                .is_some_and(|a| a.iter().any(|k| k == key))
        {
            return Err(format!("invalid_preview: empty {key}"));
        }
    }
    for k in ["description", "background", "goal", "scope", "nonGoals"] {
        let text = p[k].as_str().ok_or_else(|| {
            format!(
                "invalid_preview: text preview.{k}: expected string, got {}",
                json_type(&p[k])
            )
        })?;
        // Omitted fields come from saved user context, not new model output.
        // Their exact original text is preserved and excluded from Task patches.
        let retained_context = v["omittedPreviewFields"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == k));
        if !retained_context && text.chars().take(12001).count() > 12000 {
            return Err(format!(
                "invalid_preview: text preview.{k}: exceeds 12000 characters (at least 12001)"
            ));
        }
    }
    for k in ["constraints", "completionCriteria", "initialApproach"] {
        for s in list(&p[k])? {
            if s.as_str()
                .is_none_or(|s| s.chars().take(12001).count() > 12000)
            {
                return Err("invalid_preview: list text".into());
            }
        }
    }
    let mut ids = std::collections::HashSet::new();
    for a in list(&p["assumptions"])? {
        keys(a, &["id", "text", "basis", "sourceClaimIds"])?;
        if !ids.insert(string(a, "id")?)
            || string(a, "text")?.chars().take(12001).count() > 12000
            || !matches!(
                a["basis"].as_str(),
                Some("user_context" | "source" | "model_inference")
            )
        {
            return Err("invalid_preview: assumption".into());
        }
        let sources = list(&a["sourceClaimIds"])?;
        if a["basis"] == "source" && sources.is_empty() {
            return Err(
                "invalid_reference_binding: source assumption requires sourceClaimIds".into(),
            );
        }
    }
    let claims = list(&v["claimSources"])?;
    for c in claims {
        keys(
            c,
            &[
                "claimId",
                "documentId",
                "documentVersion",
                "section",
                "role",
            ],
        )?;
        for k in ["claimId", "documentId", "documentVersion", "role"] {
            string(c, k)?;
        }
        if !c["section"].is_string() {
            return Err("invalid_reference_binding".into());
        }
        let field = string(c, "claimId")?.split(':').next().unwrap_or("");
        if p.get(field).is_none() {
            return Err("invalid_reference_binding".into());
        }
    }
    for a in list(&p["assumptions"])? {
        for cid in list(&a["sourceClaimIds"])? {
            if !claims.iter().any(|c| c["claimId"] == *cid) {
                return Err("invalid_reference_binding".into());
            }
        }
    }
    validate_planner(&json!({"retrieval":v["optionalInvestigation"]}))?;
    Ok(())
}
pub(crate) fn head(c: &Connection, session: &str) -> Result<i64, String> {
    c.query_row(
        "SELECT current_version FROM work_previews WHERE session_id=?",
        [session],
        |r| r.get(0),
    )
    .optional()
    .map(|v| v.unwrap_or(0))
    .map_err(|e| e.to_string())
}
fn context_key(v: &Value) -> Value {
    json!({"messages":v["messages"],"taskSnapshot":v["taskSnapshot"],"originalCapture":v["originalCapture"],"hierarchyContext":v["hierarchyContext"],"draftRevision":v["draftRevision"]})
}
fn source_current(c: &Connection, r: &Value) -> Result<bool, String> {
    c.query_row("SELECT EXISTS(SELECT 1 FROM vault_search_units u JOIN vault_documents d ON d.path=u.path AND d.source_hash=u.source_revision WHERE u.document_id=? AND u.source_revision=? AND u.section=?)",params![string(r,"documentId")?,string(r,"documentVersion")?,r["section"].as_str().unwrap_or("")],|r|r.get(0)).map_err(|e|e.to_string())
}
pub(crate) fn is_current(
    tx: &Transaction<'_>,
    input: &Value,
    payload: &Value,
) -> Result<bool, String> {
    let session = string(input, "sessionId")?;
    if assistance::ensure_refinement_mutable(tx, session).is_err() {
        return Ok(false);
    }
    let current = assistance::image_context(&assistance::refinement_context(tx, session)?).0;
    if head(tx, session)? != number(input, "expectedPreviewVersion")?
        || context_key(&current) != context_key(&input["promptContext"])
        || (payload["generationMode"] == "fast_direct" && has_reference_context(&current))
    {
        return Ok(false);
    }
    for r in list(&payload["references"])? {
        if !source_current(tx, r)? {
            return Ok(false);
        }
        if let Some(root) = payload["sourceRoot"].as_str() {
            if vault::read(Path::new(root), string(r, "path")?, "en")
                .ok()
                .is_none_or(|v| v["source_hash"] != r["documentVersion"])
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
pub(super) fn retrieve(
    db: &Path,
    vault_root: &Path,
    semantic: &SemanticEngine,
    intent: &RetrievalIntent,
) -> Result<(String, Vec<Value>), String> {
    validate_retrieval_intent(intent).map_err(|e| e.to_string())?;
    if !intent.needed {
        return Ok(("not_needed".into(), vec![]));
    }
    if intent.queries.len() > 4 || intent.queries.iter().any(|q| q.chars().count() > 500) {
        return Err("invalid_retrieval_intent: query budget".into());
    }
    let request_hash = hash(&serde_json::to_value(intent).map_err(|e| e.to_string())?);
    let mut refs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut queries = intent.queries.clone();
    if let Some(requery) = &intent.requery {
        queries.extend(requery.queries.iter().take(2).cloned());
    }
    for query in queries {
        let results = vault::search(db, semantic, &query, 16, 0, true)
            .map_err(|_| "necessary_retrieval_failed")?;
        for item in results["results"].as_array().into_iter().flatten() {
            if !intent.aspects.is_empty()
                && !intent
                    .aspects
                    .iter()
                    .any(|a| Some(a.as_str()) == item["aspect"].as_str())
            {
                continue;
            }
            if [
                ("informationTypes", "informationType"),
                ("statuses", "status"),
            ]
            .iter()
            .any(|(f, k)| {
                intent
                    .filters
                    .get(*f)
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty() && !a.contains(&item[*k]))
            }) {
                continue;
            }
            let identity = format!(
                "{}:{}:{}",
                item["documentId"], item["source_hash"], item["section"]
            );
            if !seen.insert(identity.clone()) {
                continue;
            }
            let exact = vault::read(vault_root, string(item, "path")?, "en")
                .map_err(|_| "reference_version_unavailable")?;
            if exact["source_hash"] != item["source_hash"] {
                return Err("reference_version_unavailable".into());
            }
            // Internal desktop scope is trusted; no MCP connection grant is reused.
            refs.push(json!({"referenceId":identity,"documentId":item["documentId"],"documentVersion":item["source_hash"],"section":item["section"],"path":item["path"],"title":item["title"],"aspect":item["aspect"],"informationType":item["informationType"],"status":item["status"],"excerpt":item["snippet"],"retrievalRequestHash":request_hash,"evidenceScope":"local_exact_revision"}));
            if refs.len() == 16 {
                break;
            }
        }
        if refs.len() == 16 {
            break;
        }
    }
    Ok((
        if refs.is_empty() {
            "no_suitable_result"
        } else {
            "results"
        }
        .into(),
        refs,
    ))
}
fn has_reference_context(context: &Value) -> bool {
    ["documentMentions", "referenceFindings"].iter().any(|key| {
        context.get(key).is_some_and(|value| {
            !value.is_null() && value.as_array().is_none_or(|entries| !entries.is_empty())
        })
    })
}

// A stored source-bound preview is conservatively regenerated by the ordinary
// flow rather than trusting a new model decision to ignore its source context.
pub(crate) fn fast_eligible(db: &Path, input: &Value) -> Result<bool, String> {
    if has_reference_context(&input["promptContext"]) {
        return Ok(false);
    }
    if input["expectedPreviewVersion"].as_i64().unwrap_or(0) > 0 {
        let connection = database::open(db)?;
        let source_bound: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM work_preview_references r JOIN work_previews p ON p.id=r.preview_id WHERE p.session_id=? AND r.version=p.current_version)",
            [string(input, "sessionId")?], |row| row.get(0),
        ).map_err(|e| e.to_string())?;
        if source_bound {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn recoverable_fast_error(error: &str) -> bool {
    // An experimental wire shape may be rejected by a local provider or by the
    // strict native validator. Only this first-stage incompatibility permits a
    // bounded fallback. Do not retry refusals, network/timeout failures, or a
    // failed necessary retrieval/finalizer.
    [
        "invalid_prompt_output",
        "invalid_preview",
        "preview_response_schema",
        "structured_output_request_rejected",
        "structured_output_incomplete",
        "Provider response was not valid JSON",
        "Provider response did not include content",
    ]
    .iter()
    .any(|prefix| error.starts_with(prefix))
}

/// Bounded search hints from actual user-entered text only. The full original
/// context still goes to the finalizer. These are search queries, not findings.
fn prefetch_plan(context: &Value) -> Option<Value> {
    let mut queries = Vec::<String>::new();
    // Preserve an adjacent title phrase as a lexical hint rather than requiring
    // every generic title token to occur in a document. It is never generated
    // or inferred from the query; actual retrieval returns exact source units.
    if let Some(title) = context["taskSnapshot"]["title"].as_str() {
        let words: Vec<&str> = title.split_whitespace().collect();
        if words.len() > 2 {
            let hint = words[words.len()-2..].join(" ");
            if !hint.is_empty() && hint.chars().count() <= 500 { queries.push(hint); }
        }
    }
    for value in [
        &context["taskSnapshot"]["title"],
        &context["taskSnapshot"]["detail"],
        &context["originalCapture"]["text"],
    ].into_iter().chain(context["messages"].as_array().into_iter().flatten().rev()
        .filter(|message| message["role"] == "user").map(|message| &message["body"])) {
        if let Some(text) = value.as_str() {
            let query: String = text.trim().chars().take(500).collect();
            if !query.is_empty() && !queries.contains(&query) { queries.push(query); }
            if queries.len() == 4 { break; }
        }
    }
    (!queries.is_empty()).then(|| json!({"retrieval":{"needed":true,
        "reason":"Read-only search of recorded request text before drafting; not a relevance or adequacy judgment",
        "queries":queries,"aspects":[],"filters":{},"requery":null},"generationStatus":"complete"}))
}

pub(crate) async fn prepare(
    db: &Path,
    settings: &Path,
    vault_root: &Path,
    semantic: &SemanticEngine,
    input: &Value,
) -> Result<Value, String> {
    let routes = crate::agents::profiles::resolve(settings)?;
    let fast_requested = routes.fast_preview_enabled()?;
    // Existing source-bound sessions and fused replies stay on their original
    // guarded workflow. A prefetch miss spends no model call before fallback.
    let mut prefetch_miss_ms = None;
    if routes.prefetch_preview_enabled()? && input.get("fusedTurnDecision").is_none()
        && fast_eligible(db, input)? {
        let start = std::time::Instant::now();
        match prepare_flow(db, settings, vault_root, semantic, input, &routes, false, true).await {
            Ok(result) => return Ok(result),
            Err(error) if error == "prefetch_requires_planner" => {
                prefetch_miss_ms = Some(start.elapsed().as_millis());
            }
            Err(error) => return Err(error),
        }
    }
    if fast_requested && fast_eligible(db, input)? {
        let start = std::time::Instant::now();
        match prepare_flow(db, settings, vault_root, semantic, input, &routes, true, false).await {
            Ok(mut result) => {
                if let Some(ms) = prefetch_miss_ms { result["stageTimings"]["prefetchMissMs"] = json!(ms); }
                return Ok(result);
            }
            Err(error) if error == "fast_candidate_fallback" => {
                let failed_fast_ms = start.elapsed().as_millis();
                let mut result =
                    prepare_flow(db, settings, vault_root, semantic, input, &routes, false, false).await?;
                result["generationMode"] = json!("fast_fallback");
                result["stageTimings"]["fastDecisionMs"] = json!(failed_fast_ms);
                if let Some(ms) = prefetch_miss_ms { result["stageTimings"]["prefetchMissMs"] = json!(ms); }
                return Ok(result);
            }
            Err(error) => return Err(error),
        }
    }
    let mut result =
        prepare_flow(db, settings, vault_root, semantic, input, &routes, false, false).await?;
    if let Some(ms) = prefetch_miss_ms { result["stageTimings"]["prefetchMissMs"] = json!(ms); }
    if fast_requested {
        result["generationMode"] = json!("fast_reference_guard");
    }
    Ok(result)
}

async fn prepare_flow(
    db: &Path,
    settings: &Path,
    vault_root: &Path,
    semantic: &SemanticEngine,
    input: &Value,
    routes: &AgentRoutes,
    fast: bool,
    prefetch: bool,
) -> Result<Value, String> {
    let context = json!({"locale":input["locale"],"session":input["promptContext"]});
    let images = input["images"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let task = string(input, "modelTask")?;
    let flow = if prefetch {
        routes.native_workflow("reference_aware_preview", &["prefetch_exact_references"], &[])?
    } else { routes.preview_workflow(fast)? };
    let mut planner: Option<Value> = None;
    let mut retrieved: Option<(String, Vec<Value>)> = None;
    let mut output: Option<Value> = None;
    let mut planner_ms = 0;
    let mut retrieval_ms = 0;
    let mut finalizer_ms = 0;
    let mut fast_decision_ms = 0;
    let mut flags = HashMap::new();
    let mut generation_mode = "normal";
    let mut stage_metrics = json!({});
    let mut generated_id = PromptId::WorkPreviewFinalizer;
    for step in flow.steps() {
        if !step.enabled(&flags)? {
            continue;
        }
        let started = std::time::Instant::now();
        if step.native.is_some() {
            match step.native_id()? {
                "prefetch_exact_references" => {
                    if !prefetch || planner.is_some() || retrieved.is_some() { return Err("invalid_prefetch_graph".into()); }
                    let plan = prefetch_plan(&input["promptContext"]).ok_or("prefetch_requires_planner")?;
                    let intent = validate_planner(&plan)?;
                    let (outcome, mut refs) = retrieve(db, vault_root, semantic, &intent)?;
                    if outcome != "results" || refs.is_empty() { return Err("prefetch_requires_planner".into()); }
                    crate::workflow_foundation::preview_references::assign(&mut refs)?;
                    planner = Some(plan);
                    retrieved = Some((outcome, refs));
                    retrieval_ms = started.elapsed().as_millis();
                    generation_mode = "prefetch_finalizer";
                }
                "retrieve_exact_references" => {
                    let plan = planner.as_ref().ok_or("workflow_plan_required")?;
                    if retrieved.is_some() {
                        return Err("workflow_duplicate_retrieval".into());
                    }
                    let intent = validate_planner(plan)?;
                    let (mut outcome, mut refs) = retrieve(db, vault_root, semantic, &intent)?;
                    if plan["generationStatus"] == "partial" {
                        outcome = "unverified".into();
                    }
                    for reference in input["promptContext"]["documentMentions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                    {
                        if refs.iter().any(|r| {
                            r["documentId"] == reference["documentId"]
                                && r["documentVersion"] == reference["documentVersion"]
                                && r["section"] == reference["section"]
                        }) {
                            continue;
                        }
                        let exact = vault::read(vault_root, string(reference, "path")?, "en")?;
                        if exact["source_hash"] != reference["documentVersion"] {
                            return Err("reference_version_unavailable".into());
                        }
                        refs.push(reference.clone());
                    }
                    crate::workflow_foundation::preview_references::assign(&mut refs)?;
                    if !refs.is_empty() {
                        outcome = "results".into();
                    }
                    retrieved = Some((outcome, refs));
                    retrieval_ms = started.elapsed().as_millis();
                }
                _ => return Err("unknown_preview_native_step".into()),
            }
            continue;
        }
        let agent = step.prompt_contract()?;
        match step.id.as_str() {
            "fast_decide" => {
                if agent != PromptId::WorkPreviewFast || !fast || planner.is_some() {
                    return Err("workflow_fast_contract_mismatch".into());
                }
                let fused = input.get("fusedTurnDecision");
                let (decision, direct_agent) = if let Some(decision) = fused {
                    // Internal durable queue input only. Bind to the completed response
                    // job that produced it; manual regenerate never supplies this key.
                    let connection = database::open(db)?;
                    let bound: bool = connection.query_row(
                        "SELECT EXISTS(SELECT 1 FROM task_assistance_jobs WHERE id=? AND subject_id=? AND status='completed' AND prompt_id='work_preview_turn_fast' AND json_extract(result_json,'$.fusedDecisionHash')=?)",
                        params![string(input,"responseJobId")?,string(input,"sessionId")?,assistance::digest(&decision.to_string())], |r| r.get(0)
                    ).map_err(|e|e.to_string())?;
                    if !bound
                        || crate::workflow_foundation::structured_output::validate_fast_output(
                            decision,
                        )
                        .is_err()
                    {
                        return Err("fast_candidate_fallback".into());
                    }
                    (decision.clone(), PromptId::WorkPreviewTurnFast)
                } else {
                    let (decision, metrics) = match provider_json_with_images_measured(
                        settings,
                        task,
                        agent,
                        context.clone(),
                        images,
                        None,
                    )
                    .await
                    {
                        Ok(result) => result,
                        Err(error) if recoverable_fast_error(&error) => {
                            return Err("fast_candidate_fallback".into())
                        }
                        Err(error) => return Err(error),
                    };
                    fast_decision_ms = started.elapsed().as_millis();
                    stage_metrics["fastDecision"] = metrics;
                    (decision, PromptId::WorkPreviewFast)
                };
                let plan =
                    json!({"retrieval": decision["retrieval"], "generationStatus":"complete"});
                let intent = validate_planner(&plan).map_err(|_| "fast_candidate_fallback")?;
                flags.insert("requires_finalizer".into(), intent.needed);
                if intent.needed {
                    generation_mode = "fast_retrieval";
                } else {
                    let mut candidate = decision["candidate"].clone();
                    let normalization_context = json!({"context":context,"planner":plan,"retrievalOutcome":"not_needed","references":[]});
                    // The strict fast validator has already rejected missing
                    // fields or source claims. Reuse the normal finalizer's
                    // status metadata and validation before any persistence.
                    normalize_response(
                        PromptId::WorkPreviewFinalizer,
                        &mut candidate,
                        &normalization_context,
                    );
                    if candidate["generationStatus"] != "complete"
                        || validate_output(&candidate).is_err()
                    {
                        return Err("fast_candidate_fallback".into());
                    }
                    retrieved = Some(("not_needed".into(), vec![]));
                    output = Some(candidate);
                    generated_id = direct_agent;
                    generation_mode = "fast_direct";
                }
                planner = Some(plan);
            }
            "plan" => {
                if agent != PromptId::WorkPreviewPlanner {
                    return Err("workflow_plan_contract_mismatch".into());
                }
                if planner.is_some() {
                    return Err("workflow_duplicate_plan".into());
                }
                let (plan, metrics) = provider_json_with_images_measured(
                    settings,
                    task,
                    agent,
                    context.clone(),
                    images,
                    None,
                )
                .await?;
                planner = Some(plan);
                stage_metrics["planner"] = metrics;
                planner_ms = started.elapsed().as_millis();
            }
            "finalize" => {
                // The saved preview revision is bound to this typed schema/version.
                if agent != PromptId::WorkPreviewFinalizer {
                    return Err("workflow_finalizer_contract_mismatch".into());
                }
                let plan = planner.as_ref().ok_or("workflow_plan_required")?;
                let (outcome, refs) = retrieved.as_ref().ok_or("workflow_retrieval_required")?;
                if output.is_some() {
                    return Err("workflow_duplicate_finalization".into());
                }
                let finalizer_context = json!({"context":context,"planner":{"retrieval":plan["retrieval"],"generationStatus":plan["generationStatus"]},"retrievalOutcome":outcome,"references":refs});
                // Encode only opaque reference IDs; parse_completion still validates
                // the exact scoped catalogue and restores document/version/section.
                // Persisted reference tuples and source freshness checks are unchanged.
                let mut finalizer_context = if prefetch {
                    crate::workflow_foundation::preview_references::InvestigationAliases::encode(&finalizer_context)?.0
                } else { finalizer_context };
                if prefetch && routes.compact_preview_wire_enabled()? {
                    finalizer_context["previewWireFormat"] = json!(if routes.compact_preview_facts_enabled()? { "compact_facts_v2" } else { "compact_v1" });
                }
                let (result, metrics) = provider_json_with_images_measured(
                    settings, task, agent, finalizer_context, images, None,
                ).await?;
                output = Some(result);
                stage_metrics["finalizer"] = metrics;
                finalizer_ms = started.elapsed().as_millis();
            }
            _ => return Err(format!("unknown_preview_agent_step: {}", step.id)),
        }
    }
    let (outcome, refs) = retrieved.ok_or("workflow_retrieval_required")?;
    let mut output = output.ok_or("workflow_finalization_required")?;
    // An evidence-independent or partial prefetch candidate does not establish
    // retrieval adequacy. Let the existing planning path decide; no retry on
    // transport errors, and no candidate persisted before the fallback.
    if prefetch && (output["generationStatus"] != "complete" || output["claimSources"].as_array().is_none_or(Vec::is_empty)) {
        return Err("prefetch_requires_planner".into());
    }
    retain_recorded_assumptions(&mut output);
    let fields = finalize(&output, &refs)
        .map_err(|error| format!("preview_reference_membership: {error}"))?;
    // Preserve existing Task/Capture proposal consumers while exposing structured fields.
    let mut patch = task_fields(&fields);
    if input["taskBinding"]["id"].is_string() {
        preserve_omitted_task_fields(&mut patch, &output["omittedPreviewFields"]);
    }
    let proposal = if input["taskBinding"]["id"].is_string() {
        json!({"id":"work-preview","type":"task_patch","payload":{"patch":patch,"expectedTaskRevision":input["taskBinding"]["taskRevision"],"hierarchyContextHash":input["hierarchyContextHash"]}})
    } else {
        json!({"id":"work-preview","type":"new_task","payload":patch})
    };
    let mut timings =
        json!({"plannerMs":planner_ms,"retrievalMs":retrieval_ms,"finalizerMs":finalizer_ms});
    if fast {
        timings["fastDecisionMs"] = json!(fast_decision_ms);
    }
    Ok(
        json!({"generationStatus":output["generationStatus"],"generationDiagnostics":output["generationDiagnostics"],"omittedPreviewFields":output["omittedPreviewFields"],"stageTimings":timings,"stageMetrics":stage_metrics,"generationMode":generation_mode,"generatedPromptId":generated_id.as_str(),"sourceRoot":vault_root,"proposals":[proposal],"structuredPreview":fields,"claimSources":output["claimSources"],"references":refs,"retrievalOutcome":outcome,"optionalInvestigation":output["optionalInvestigation"]}),
    )
}
/// An inferred assumption is not a recorded open question. Keep existing
/// immutable preview versions unchanged; apply only to new generated fields.
fn retain_recorded_assumptions(output: &mut Value) {
    let mut removed = std::collections::HashSet::new();
    let mut retained = std::collections::HashSet::new();
    if let Some(assumptions) = output["preview"]["assumptions"].as_array_mut() {
        assumptions.retain(|a| {
            let keep = matches!(a["basis"].as_str(), Some("user_context" | "source"));
            let ids = if keep { &mut retained } else { &mut removed };
            ids.extend(
                a["sourceClaimIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            );
            keep
        });
    }
    if let Some(claims) = output["claimSources"].as_array_mut() {
        claims.retain(|c| {
            c["claimId"].as_str().is_none_or(|id| {
                !id.starts_with("assumptions:") || !removed.contains(id) || retained.contains(id)
            })
        });
    }
}
pub(super) fn preserve_omitted_task_fields(patch: &mut Value, omitted: &Value) {
    let absent = |k: &str| {
        omitted
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(k)))
    };
    let Some(patch) = patch.as_object_mut() else {
        return;
    };
    for (source, target) in [
        ("title", "title"),
        ("goal", "outcome"),
        ("scope", "scope"),
        ("nonGoals", "nonGoals"),
        ("completionCriteria", "validationCriteria"),
    ] {
        if absent(source) {
            patch.remove(target);
        }
    }
    // These fields form one canonical Detail. Omission of an optional section
    // must not discard an explicitly supplied description or approach. The
    // normalizer supplies the exact saved detail when description is omitted.
    if [
        "description",
        "background",
        "constraints",
        "initialApproach",
    ]
    .iter()
    .all(|k| absent(k))
    {
        patch.remove("detail");
    }
}
// Adopt current criteria instead of accumulating superseded AI items.
// Preserve checked evidence and manual additions/edits. Only an unchecked
// generated item with its original content-derived ID may be removed.
pub(super) fn apply_completion_checklist(
    tx: &Transaction<'_>,
    task: &str,
    fields: &Value,
    omitted: &Value,
) -> Result<(), String> {
    crate::adapters::sqlite::task_repository::ensure_task_mutable(tx, task)?;
    if omitted
        .as_array()
        .is_some_and(|keys| keys.iter().any(|k| k == "completionCriteria"))
    {
        return Ok(());
    }
    // Older previews without this field are not an explicit empty checklist.
    let Some(values) = fields["completionCriteria"].as_array() else {
        return Ok(());
    };
    let criteria: std::collections::HashSet<&str> = values
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut statement = tx.prepare(
        "SELECT id,body FROM task_checklist_items WHERE task_id=? AND checked=0 AND id LIKE 'preview-criterion:%'"
    ).map_err(|e| e.to_string())?;
    let existing = statement
        .query_map([task], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(statement);
    for (item, body) in existing {
        let original_id = format!("preview-criterion:{}", hash(&json!([task, body.trim()])));
        if item == original_id && !criteria.contains(body.trim()) {
            tx.execute(
                "DELETE FROM task_checklist_items WHERE id=? AND task_id=? AND checked=0",
                params![item, task],
            ).map_err(|e| e.to_string())?;
        }
    }
    // Iterate the preview's original ordering, not the hash set.
    for body in values
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let item = format!("preview-criterion:{}", hash(&json!([task, body])));
        tx.execute(
            "INSERT OR IGNORE INTO task_checklist_items(id,task_id,body,checked,created_at,updated_at) SELECT ?,?,?,0,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP WHERE NOT EXISTS(SELECT 1 FROM task_checklist_items WHERE task_id=? AND trim(body)=?)",
            params![item, task, body, task, body],
        ).map_err(|e|e.to_string())?;
    }
    Ok(())
}

pub(super) fn task_fields(f: &Value) -> Value {
    let lines = |k: &str| {
        f[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    };
    json!({"title":f["title"].as_str().or(f["description"].as_str()).unwrap_or(""),"detail":format!("{}\n\n{}\n\n{}\n\n{}",f["description"].as_str().unwrap_or(""),f["background"].as_str().unwrap_or(""),lines("constraints"),lines("initialApproach")),"outcome":f["goal"],"scope":f["scope"],"nonGoals":f["nonGoals"],"validationCriteria":lines("completionCriteria")})
}
pub(crate) fn save_generated_tx(
    tx: &Transaction<'_>,
    input: &Value,
    p: &Value,
    job: &str,
    context: i64,
) -> Result<Value, String> {
    let session = string(input, "sessionId")?;
    let preview = tx
        .query_row(
            "SELECT id FROM work_previews WHERE session_id=?",
            [session],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or_else(id);
    let next = head(tx, session)? + 1;
    let fields = &p["structuredPreview"];
    let mut stored_fields = fields.clone();
    stored_fields["_generation"] = json!({"omittedPreviewFields":p["omittedPreviewFields"],"generationStatus":p["generationStatus"],"generationDiagnostics":p["generationDiagnostics"]});
    tx.execute("INSERT OR IGNORE INTO work_previews(id,session_id,subject_type,subject_id) SELECT ?,id,CASE WHEN task_id IS NULL THEN 'capture' ELSE 'task' END,COALESCE(task_id,capture_id) FROM refinement_sessions WHERE id=?",params![preview,session]).map_err(|e|e.to_string())?;
    let generated_id = match p["generatedPromptId"].as_str() {
        None | Some("work_preview_finalizer") => PromptId::WorkPreviewFinalizer,
        Some("work_preview_fast") if p["generationMode"] == "fast_direct" => {
            PromptId::WorkPreviewFast
        }
        Some("work_preview_turn_fast") if p["generationMode"] == "fast_direct" => {
            PromptId::WorkPreviewTurnFast
        }
        _ => return Err("invalid_preview_generation_agent".into()),
    };
    let prompt_version = crate::workflow_foundation::prompt_definition(generated_id).version;
    tx.execute("INSERT INTO work_preview_versions(preview_id,version,derivation_kind,generation_job_id,task_revision,context_revision,locale,fields_json,content_hash,prompt_id,prompt_version) VALUES(?,?,'generated',?,?,?,?,?,?,?,?)",params![preview,next,job,input["taskBinding"]["taskRevision"].as_i64(),context,input["locale"].as_str().unwrap_or("en"),stored_fields.to_string(),hash(fields),generated_id.as_str(),prompt_version]).map_err(|e|e.to_string())?;
    if matches!(
        generated_id,
        PromptId::WorkPreviewFast | PromptId::WorkPreviewTurnFast
    ) {
        tx.execute(
            "UPDATE ai_jobs_v2 SET prompt_id=?,prompt_version=? WHERE id=? AND status='running'",
            params![generated_id.as_str(), prompt_version, job],
        )
        .map_err(|e| e.to_string())?;
    }
    for a in list(&fields["assumptions"])? {
        tx.execute("INSERT INTO work_preview_assumptions(preview_id,version,id,text,status,basis,source_claim_ids_json) VALUES(?,?,?,?,'open',?,?)",params![preview,next,string(a,"id")?,string(a,"text")?,string(a,"basis")?,a["sourceClaimIds"].to_string()]).map_err(|e|e.to_string())?;
    }
    for r in list(&p["references"])? {
        let claims = list(&p["claimSources"])?
            .iter()
            .filter(|c| {
                c["documentId"] == r["documentId"]
                    && c["documentVersion"] == r["documentVersion"]
                    && c["section"] == r["section"]
            })
            .collect::<Vec<_>>();
        let ids = claims
            .iter()
            .map(|c| c["claimId"].clone())
            .collect::<Vec<_>>();
        let role = claims
            .first()
            .and_then(|c| c["role"].as_str())
            .unwrap_or("discovered");
        let mut metadata = r.clone();
        metadata["claimUses"] = json!(claims
            .iter()
            .map(|claim| {
                let statement = super::super::reference_provenance::claim_statement(
                    fields,
                    claim["claimId"].as_str().unwrap_or(""),
                )
                .ok_or("invalid_reference_binding: persistence: empty grounded statement")?;
                Ok(json!({"claimId":claim["claimId"],"role":claim["role"],"statement":statement}))
            })
            .collect::<Result<Vec<Value>, &str>>()?);
        tx.execute("INSERT INTO work_preview_references(id,preview_id,version,retrieval_request_hash,source_bundle_hash,document_id,document_version,section,metadata_json,role,claim_ids_json) VALUES(?,?,?,?,?,?,?,?,?,?,?)",params![id(),preview,next,string(r,"retrievalRequestHash")?,hash(&p["references"]),string(r,"documentId")?,string(r,"documentVersion")?,r["section"].as_str().unwrap_or(""),metadata.to_string(),role,json!(ids).to_string()]).map_err(|e|e.to_string())?;
        for claim in claims {
            let statement = super::super::reference_provenance::claim_statement(
                fields,
                string(claim, "claimId")?,
            )
            .ok_or("invalid_reference_binding: persistence: empty grounded statement")?;
            tx.execute("INSERT INTO reference_interactions(id,preview_id,context_revision,document_id,document_version,section,kind,use_scope,reason,preview_version) VALUES(?,?,?,?,?,?,'used',?,?,?)",params![id(),preview,context,string(r,"documentId")?,string(r,"documentVersion")?,r["section"].as_str().unwrap_or(""),string(claim,"claimId")?,statement,next]).map_err(|e|e.to_string())?;
        }
    }
    tx.execute("UPDATE work_previews SET current_version=?,context_revision=?,task_revision=?,updated_at=CURRENT_TIMESTAMP WHERE id=?",params![next,context,input["taskBinding"]["taskRevision"].as_i64(),preview]).map_err(|e|e.to_string())?;
    Ok(
        json!({"previewId":preview,"version":next,"contentHash":hash(fields),"fields":fields,"references":p["references"],"retrievalOutcome":p["retrievalOutcome"],"generationStatus":p["generationStatus"],"generationDiagnostics":p["generationDiagnostics"]}),
    )
}
fn rows(c: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Value>, String> {
    c.prepare(sql)
        .and_then(|mut s| {
            s.query_map(args, |r| {
                let raw: String = r.get(0)?;
                Ok(serde_json::from_str(&raw).unwrap_or(Value::Null))
            })?
            .collect()
        })
        .map_err(|e| e.to_string())
}
pub(crate) fn current_findings(c: &Connection, session: &str) -> Result<Value, String> {
    Ok(json!(rows(c,"SELECT json_object('priority',f.priority,'summary',f.summary,'references',json(f.reference_ids_json)) FROM work_preview_findings f JOIN work_preview_investigations i ON i.id=f.investigation_id JOIN work_previews p ON p.id=i.preview_id WHERE p.session_id=? AND i.state='completed' AND i.context_revision=p.context_revision ORDER BY f.rowid",[session])?))
}

pub(crate) fn schedule_investigation(
    db: &Path,
    settings: &Path,
    vault_root: &Path,
    semantic: &SemanticEngine,
    input: &Value,
    p: &Value,
    context: i64,
) -> Result<(), String> {
    let intent = validate_planner(&json!({"retrieval":p["optionalInvestigation"]}))?;
    if !intent.needed {
        return Ok(());
    }
    let preview = database::open(db)?
        .query_row(
            "SELECT id FROM work_previews WHERE session_id=?",
            [string(input, "sessionId")?],
            |r| r.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?;
    let investigation = start_investigation(
        db,
        &preview,
        context,
        "speculative_search",
        &p["optionalInvestigation"],
    )?;
    let (db, settings, vault_root, semantic, input, p) = (
        db.to_owned(),
        settings.to_owned(),
        vault_root.to_owned(),
        semantic.clone(),
        input.clone(),
        p.clone(),
    );
    tokio::spawn(async move {
        let outcome = investigate(
            &db,
            &settings,
            &vault_root,
            &semantic,
            &investigation,
            context,
            InvestigationRequest {
                input: &input,
                proposal: &p,
                intent: &intent,
            },
        )
        .await;
        if outcome.is_err() {
            if let Ok(c) = database::open(&db) {
                let _=c.execute("UPDATE work_preview_investigations SET state='failed',safe_error='optional_investigation_failed',finished_at=CURRENT_TIMESTAMP WHERE id=? AND state IN ('queued','running')",[investigation]);
            }
        }
    });
    Ok(())
}
struct InvestigationRequest<'a> {
    input: &'a Value,
    proposal: &'a Value,
    intent: &'a RetrievalIntent,
}

async fn investigate(
    db: &Path,
    settings: &Path,
    vault_root: &Path,
    semantic: &SemanticEngine,
    investigation: &str,
    context: i64,
    request: InvestigationRequest<'_>,
) -> Result<(), String> {
    let InvestigationRequest {
        input,
        proposal: p,
        intent,
    } = request;
    if database::open(db)?
        .execute(
            "UPDATE work_preview_investigations SET state='running' WHERE id=? AND state='queued'",
            [investigation],
        )
        .map_err(|e| e.to_string())?
        == 0
    {
        return Ok(());
    }
    let routes = crate::agents::profiles::resolve(settings)?;
    let flow = routes.native_workflow(
        "reference_aware_investigation",
        &["retrieve_exact_references"],
        &["has_references"],
    )?;
    let mut retrieved: Option<(String, Vec<Value>)> = None;
    let mut findings = None;
    let mut flags = HashMap::new();
    for step in flow.steps() {
        if !step.enabled(&flags)? {
            continue;
        }
        if step.native.is_some() {
            match step.native_id()? {
                "retrieve_exact_references" => {
                    if retrieved.is_some() {
                        return Err("workflow_duplicate_retrieval".into());
                    }
                    let (outcome, refs) = retrieve(db, vault_root, semantic, intent)?;
                    flags.insert("has_references".to_owned(), !refs.is_empty());
                    retrieved = Some((outcome, refs));
                }
                _ => return Err("unknown_investigation_native_step".into()),
            }
            continue;
        }
        match step.id.as_str() {
            "investigate" => {
                let (_, refs) = retrieved.as_ref().ok_or("workflow_retrieval_required")?;
                if findings.is_some() || refs.is_empty() {
                    return Err("invalid_investigation_step".into());
                }
                let agent = step.prompt_contract()?;
                if agent != PromptId::WorkPreviewInvestigation {
                    return Err("workflow_investigation_contract_mismatch".into());
                }
                let result = provider_json_with_images(
                    settings, string(input,"modelTask")?, agent,
                    json!({"locale":input["locale"],"session":input["promptContext"],"preview":p["structuredPreview"],"references":refs}),
                    &[], None,
                ).await?;
                let result = list(&result["findings"])?.clone();
                if result.len() > 16 {
                    return Err("invalid findings".into());
                }
                for f in &result {
                    if !matches!(
                        f["priority"].as_str(),
                        Some("critical" | "supporting" | "ancillary")
                    ) || string(f, "summary")?.len() > 2000
                        || list(&f["referenceIds"])?.is_empty()
                        || list(&f["referenceIds"])?
                            .iter()
                            .any(|id| !refs.iter().any(|r| r["referenceId"] == *id))
                    {
                        return Err("invalid_reference_binding".into());
                    }
                }
                findings = Some(result);
            }
            _ => return Err(format!("unknown_investigation_agent_step: {}", step.id)),
        }
    }
    let (outcome, refs) = retrieved.ok_or("workflow_retrieval_required")?;
    let findings = if refs.is_empty() {
        vec![]
    } else {
        findings.ok_or("workflow_investigation_required")?
    };
    let mut c = database::open(db)?;
    let tx = database::immediate_transaction(&mut c)?;
    assistance::ensure_refinement_mutable(&tx, string(input, "sessionId")?)?;
    let current:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM work_preview_investigations i JOIN work_previews p ON p.id=i.preview_id JOIN refinement_sessions s ON s.id=p.session_id WHERE i.id=? AND i.state='running' AND p.context_revision=? AND s.current_draft_revision=?)",params![investigation,context,context],|r|r.get(0)).map_err(|e|e.to_string())?;
    let now_context = assistance::refinement_context(&tx, string(input, "sessionId")?)?;
    let conversation_current = now_context["messages"] == input["promptContext"]["messages"]
        && now_context["taskSnapshot"] == input["promptContext"]["taskSnapshot"]
        && head(&tx, string(input, "sessionId")?)? == number(input, "expectedPreviewVersion")? + 1;
    let source_ok = refs
        .iter()
        .map(|r| source_current(&tx, r))
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .all(|v| *v);
    if !current || !source_ok || !conversation_current {
        tx.execute("UPDATE work_preview_investigations SET state='changed_context',finished_at=CURRENT_TIMESTAMP WHERE id=?",[investigation]).map_err(|e|e.to_string())?;
    } else {
        for f in findings {
            let bindings = list(&f["referenceIds"])?
                .iter()
                .filter_map(|id| refs.iter().find(|r| r["referenceId"] == *id))
                .collect::<Vec<_>>();
            tx.execute("INSERT INTO work_preview_findings(id,investigation_id,priority,summary,reference_ids_json) VALUES(?,?,?,?,?)",params![id(),investigation,string(&f,"priority")?,string(&f,"summary")?,json!(bindings).to_string()]).map_err(|e|e.to_string())?;
        }
        tx.execute("UPDATE work_preview_investigations SET state=?,source_bundle_hash=?,finished_at=CURRENT_TIMESTAMP WHERE id=?",params![if outcome=="no_suitable_result"{"no_suitable_result"}else{"completed"},hash(&json!(refs)),investigation]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}
fn version(c: &Connection, preview: &str, v: i64) -> Result<Value, String> {
    let mut result=c.query_row("SELECT fields_json,content_hash,derivation_kind,derived_from_version,task_revision,context_revision FROM work_preview_versions WHERE preview_id=? AND version=?",params![preview,v],|r|Ok(json!({"previewId":preview,"version":v,"fields":serde_json::from_str::<Value>(&r.get::<_,String>(0)?).unwrap_or(Value::Null),"contentHash":r.get::<_,String>(1)?,"derivationKind":r.get::<_,String>(2)?,"derivedFromVersion":r.get::<_,Option<i64>>(3)?,"taskRevision":r.get::<_,Option<i64>>(4)?,"contextRevision":r.get::<_,i64>(5)?}))).map_err(|e|e.to_string())?;
    if let Some(metadata) = result["fields"]
        .as_object_mut()
        .and_then(|f| f.remove("_generation"))
    {
        for key in [
            "omittedPreviewFields",
            "generationStatus",
            "generationDiagnostics",
        ] {
            result[key] = metadata[key].clone();
        }
    }
    result["assumptions"] = json!(rows(c, "SELECT json_object('id',id,'text',text,'status',status,'basis',basis,'sourceClaimIds',json(source_claim_ids_json)) FROM work_preview_assumptions WHERE preview_id=? AND version=? ORDER BY rowid", params![preview,v])?);
    result["references"]=json!(rows(c,"SELECT json_set(metadata_json,'$.documentId',document_id,'$.documentVersion',document_version,'$.section',section,'$.role',role,'$.claimIds',json(claim_ids_json)) FROM work_preview_references WHERE preview_id=? AND version=? ORDER BY rowid",params![preview,v])?);
    Ok(result)
}
fn copy_bindings(
    tx: &Transaction<'_>,
    preview: &str,
    source: i64,
    next: i64,
) -> Result<(), String> {
    tx.execute("INSERT INTO work_preview_assumptions(preview_id,version,id,text,status,basis,source_claim_ids_json,supersedes_id) SELECT preview_id,?,id,text,status,basis,source_claim_ids_json,supersedes_id FROM work_preview_assumptions WHERE preview_id=? AND version=?",params![next,preview,source]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO work_preview_references(id,preview_id,version,retrieval_request_hash,source_bundle_hash,document_id,document_version,section,chunk_index,metadata_json,role,claim_ids_json) SELECT lower(hex(randomblob(16))),preview_id,?,retrieval_request_hash,source_bundle_hash,document_id,document_version,section,chunk_index,metadata_json,role,claim_ids_json FROM work_preview_references WHERE preview_id=? AND version=?",params![next,preview,source]).map_err(|e|e.to_string())?;
    Ok(())
}
// Historical preview versions keep their original Task binding. A newer manual
// edit may advance that binding only through a persisted successful Apply of
// an ancestor in this exact preview/context, and only if no independent Task
// revision has intervened. The operation receipt identifies the exact version,
// including applications recorded before version-specific decision IDs existed.
fn applied_ancestor_receipt(
    tx: &Transaction<'_>,
    session: &str,
    preview: &str,
    selected: i64,
    context: i64,
    task: &str,
    current_revision: i64,
) -> Result<Option<(i64, Value)>, String> {
    let receipt: Option<(i64, String)> = tx.query_row(
        "WITH RECURSIVE lineage(version) AS (
            SELECT ?1
            UNION ALL
            SELECT v.derived_from_version FROM work_preview_versions v
            JOIN lineage l ON l.version=v.version
            WHERE v.preview_id=?2 AND v.derived_from_version<v.version
        )
        SELECT json_extract(o.result_json,'$.version'), o.result_json
        FROM refinement_proposal_decisions d
        JOIN task_assistance_operations o ON o.operation_id=d.operation_id
        WHERE d.session_id=?3 AND d.draft_revision=?4 AND d.decision='apply'
          AND (d.proposal_id='work-preview' OR d.proposal_id LIKE 'work-preview:%')
          AND json_extract(d.result_json,'$.id')=?5
          AND json_extract(d.result_json,'$.taskRevision')=?6
          AND json_extract(o.result_json,'$.task.id')=?5
          AND json_extract(o.result_json,'$.task.taskRevision')=?6
          AND json_extract(o.result_json,'$.version') IN (SELECT version FROM lineage)
        ORDER BY d.rowid DESC LIMIT 1",
        params![selected, preview, session, context, task, current_revision],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional().map_err(|e| e.to_string())?;
    receipt.map(|(version, result)| {
        serde_json::from_str(&result).map(|result| (version, result)).map_err(|e| e.to_string())
    }).transpose()
}

pub(crate) fn execute(
    db: &Path,
    vault_root: &Path,
    name: &str,
    input: &Value,
) -> Result<Value, String> {
    let session = string(input, "sessionId")?;
    let mut c = database::open(db)?;
    assistance::ensure_refinement_subject_visible(&c, session)?;
    if !matches!(
        name,
        "task-refinement.reference-workspace"
            | "task-refinement.reference-list"
            | "task-refinement.reference-version"
            | "task-refinement.reference-compare"
            | "task-refinement.reference-open"
    ) {
        assistance::ensure_refinement_mutable(&c, session)?;
    }
    let owner = c
        .query_row(
            "SELECT id,current_version,context_revision FROM work_previews WHERE session_id=?",
            [session],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if name == "task-refinement.reference-list"
        && input["query"].as_str().is_some_and(|q| !q.is_empty())
    {
        let intent = validate_planner(
            &json!({"retrieval":{"needed":true,"reason":"User reference lookup","queries":[input["query"]],"aspects":[],"filters":{},"requery":null}}),
        )?;
        let (_, items) = retrieve(db, vault_root, &SemanticEngine::new(None), &intent)?;
        return Ok(json!({"items":items}));
    }
    if name == "task-refinement.reference-workspace" {
        let mention_draft = mention_draft(&c, session)?;
        let generation=rows(&c,"SELECT json_object('id',id,'status',status,'executionOutcome',execution_outcome,'applicationDisposition',application_disposition,'safeError',CASE WHEN status='failed' THEN 'preview_generation_failed' ELSE '' END) FROM ai_jobs_v2 WHERE task_kind='refinement_preview' AND entity_id=? ORDER BY rowid DESC LIMIT 1",[session])?.into_iter().next();
        let Some((preview, current, context)) = owner else {
            return Ok(
                json!({"mentionDraft":mention_draft,"generation":generation,"preview":null,"references":[],"investigations":[],"findings":[]}),
            );
        };
        let versions=rows(&c,"SELECT json_object('version',version,'contentHash',content_hash,'derivationKind',derivation_kind,'derivedFromVersion',derived_from_version,'createdAt',created_at) FROM work_preview_versions WHERE preview_id=? ORDER BY version",[&preview])?;
        let investigations=rows(&c,"SELECT json_object('id',id,'state',state,'contextRevision',context_revision,'safeError',safe_error) FROM work_preview_investigations WHERE preview_id=? ORDER BY rowid",[&preview])?;
        let interactions = rows(&c, "SELECT DISTINCT json_object('documentId',document_id,'documentVersion',document_version,'section',section,'kind',kind,'contextRevision',context_revision) FROM reference_interactions WHERE preview_id=? ORDER BY rowid", [&preview])?;
        let last_run=rows(&c,"SELECT payload_json FROM refinement_drafts WHERE session_id=? ORDER BY revision DESC LIMIT 1",[session])?.into_iter().next().unwrap_or(Value::Null);
        return Ok(
            json!({"mentionDraft":mention_draft,"generation":generation,"retrievalOutcome":last_run["retrievalOutcome"],"generationStatus":last_run["generationStatus"],"generationDiagnostics":last_run["generationDiagnostics"],"stageTimings":last_run["stageTimings"],"stageMetrics":last_run["stageMetrics"],"generationMode":last_run["generationMode"],"preview":{"id":preview,"currentVersion":current,"contextRevision":context,"versions":versions,"current":version(&c,&preview,current)?},"interactions":interactions,"investigations":investigations,"findings":current_findings(&c,session)?}),
        );
    }
    if name == "task-refinement.reference-list" && owner.is_none() {
        return Ok(json!({"items":[]}));
    }
    let (preview, current, context) = owner.ok_or("preview_not_found")?;
    if name == "task-refinement.reference-usage" {
        if !source_current(&c, input)? {
            return Err("invalid_reference_binding".into());
        }
        let kind = string(input, "kind")?;
        if !matches!(kind, "used" | "excluded") {
            return Err("invalid_reference_interaction".into());
        }
        let reason = string(input, "reason")?;
        record_use(db, &preview, context, input, kind, reason)?;
        return Ok(json!({"kind":kind,"documentId":input["documentId"]}));
    }
    if name == "task-refinement.reference-list" {
        let selected = input["version"].as_i64().unwrap_or(current);
        let snapshot = version(&c, &preview, selected)?;
        return Ok(json!({"items": snapshot["references"], "orderEpoch": context}));
    }
    if name == "task-refinement.reference-version" {
        return version(&c, &preview, number(input, "version")?);
    }
    if name == "task-refinement.reference-compare" {
        let left = number(input, "left")?;
        let right = number(input, "right")?;
        return Ok(
            json!({"left":version(&c,&preview,left)?,"right":version(&c,&preview,right)?,"comparison":compare(db,&preview,left,right)?}),
        );
    }
    if name == "task-refinement.reference-open" {
        let selected = input["version"].as_i64().unwrap_or(current);
        let v = version(&c, &preview, selected)?;
        let mut available = list(&v["references"])?.clone();
        let historical_findings = rows(&c,
            "SELECT f.reference_ids_json FROM work_preview_findings f JOIN work_preview_investigations i ON i.id=f.investigation_id WHERE i.preview_id=? AND i.context_revision=?",
            params![preview, v["contextRevision"].as_i64()],
        )?;
        for references in historical_findings {
            available.extend(list(&references)?.iter().cloned());
        }
        let r = available
            .iter()
            .find(|r| {
                r["documentId"] == input["documentId"]
                    && r["documentVersion"] == input["documentVersion"]
                    && r["section"] == input["section"]
            })
            .ok_or("invalid_reference_binding")?;
        // A move changes the path, not the identity or exact source revision.
        // Resolve only through the current index; never trust a caller path.
        let path: Option<String> = c.query_row(
            "SELECT u.path FROM vault_search_units u JOIN vault_documents d ON d.path=u.path AND d.source_hash=u.source_revision WHERE u.document_id=? AND u.source_revision=? AND u.section=? LIMIT 1",
            params![string(r,"documentId")?, string(r,"documentVersion")?, r["section"].as_str().unwrap_or("")],
            |row| row.get(0),
        ).optional().map_err(|error| error.to_string())?;
        let path = path.ok_or("reference_version_unavailable")?;
        let exact = vault::read(vault_root, &path, "en")?;
        if exact["source_hash"] != r["documentVersion"] {
            return Err("reference_version_unavailable".into());
        }
        if assistance::ensure_refinement_mutable(&c, session).is_ok() {
            record_use(db, &preview, context, r, "viewed", "")?;
        }
        return Ok(json!({"reference":r,"source":exact}));
    }
    let tx = database::immediate_transaction(&mut c)?;
    assistance::ensure_refinement_mutable(&tx, session)?;
    assistance::ensure_refinement_subject_visible(&tx, session)?;
    let mut operation = input.clone();
    operation["operationName"] = json!(name);
    if let Some(result) = assistance::operation_replay(&tx, &operation)? {
        return Ok(result);
    }
    let actual = head(&tx, session)?;
    if actual != number(input, "expectedCurrentPreviewVersion")? {
        return Err("preview_head_conflict".into());
    }
    let selected = number(input, "version")?;
    let stored = version(&tx, &preview, selected)?;
    let result = match name {
        "task-refinement.reference-restore" | "task-refinement.reference-edit" => {
            let edit = name.ends_with("-edit");
            if edit && (selected != actual || stored["contentHash"] != input["expectedContentHash"])
            {
                return Err("content_hash_conflict".into());
            }
            let fields = if edit {
                input["fields"].clone()
            } else {
                stored["fields"].clone()
            };
            let remaining_omissions = stored["omittedPreviewFields"]
                .as_array()
                .map(|keys| {
                    keys.iter()
                        .filter(|key| {
                            !edit
                                || key
                                    .as_str()
                                    .is_some_and(|key| fields[key] == stored["fields"][key])
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if edit {
                let mut check = fields.clone();
                check["assumptions"] = json!([]);
                validate_output(
                    &json!({"preview":check,"claimSources":[],"omittedPreviewFields":remaining_omissions,"optionalInvestigation":{"needed":false,"reason":"User edit","queries":[],"aspects":[],"filters":{},"requery":null}}),
                )?;
                if fields["assumptions"] != stored["fields"]["assumptions"] {
                    return Err("invalid_input: assumption bindings must be preserved".into());
                }
            }
            let next = actual + 1;
            let mut persisted_fields = fields.clone();
            if stored["generationStatus"].is_string() {
                // Editing one field does not acknowledge defaults in unrelated fields.
                persisted_fields["_generation"] = json!({"omittedPreviewFields":remaining_omissions,"generationStatus":stored["generationStatus"],"generationDiagnostics":stored["generationDiagnostics"]});
            }
            tx.execute("INSERT INTO work_preview_versions(preview_id,version,derivation_kind,derived_from_version,generation_job_id,task_revision,context_revision,locale,fields_json,content_hash,prompt_id,prompt_version) SELECT preview_id,?,?,version,generation_job_id,task_revision,context_revision,locale,?,?,prompt_id,prompt_version FROM work_preview_versions WHERE preview_id=? AND version=?",params![next,if edit{"edited"}else{"restored"},persisted_fields.to_string(),hash(&fields),preview,selected]).map_err(|e|e.to_string())?;
            copy_bindings(&tx, &preview, selected, next)?;
            tx.execute("UPDATE work_previews SET current_version=?,updated_at=CURRENT_TIMESTAMP WHERE id=?",params![next,preview]).map_err(|e|e.to_string())?;
            json!({"previewId":preview,"version":next,"derivedFromVersion":selected,"contentHash":hash(&fields),"transitionCause":if edit{Value::Null}else{json!("version_restore")}})
        }
        "task-refinement.reference-apply" => {
            if selected != actual {
                return Err("preview_head_conflict".into());
            }
            if stored["contentHash"] != input["expectedContentHash"] {
                return Err("content_hash_conflict".into());
            }
            if let Some(hashes) = input["editedFieldHashes"].as_object() {
                for (k, v) in hashes {
                    if hash(&stored["fields"][k]) != v.as_str().unwrap_or("") {
                        return Err("content_hash_conflict".into());
                    }
                }
            }
            let (capture, mut task): (Option<String>, Option<String>) = tx
                .query_row(
                    "SELECT capture_id,task_id FROM refinement_sessions WHERE id=?",
                    [session],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|e| e.to_string())?;
            task = assistance::refinement_context(&tx, session)?["taskId"]
                .as_str()
                .map(str::to_owned)
                .or(task);
            let mut expected = input["expectedTaskRevision"].as_i64();
            if task.is_some() && expected != stored["taskRevision"].as_i64() {
                return Err("task_revision_conflict".into());
            }
            let latest:Option<String>=tx.query_row("SELECT id FROM task_assistance_jobs WHERE kind='refinement_response' AND subject_id=? ORDER BY rowid DESC LIMIT 1",[session],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
            let origin:Option<String>=tx.query_row("SELECT json_extract(j.input_json,'$.responseJobId') FROM work_preview_versions v LEFT JOIN ai_jobs_v2 j ON j.id=v.generation_job_id WHERE v.preview_id=? AND v.version=?",params![preview,actual],|r|r.get(0)).map_err(|e|e.to_string())?;
            if latest != origin {
                return Err("context_revision_conflict".into());
            }
            let session_context = assistance::refinement_context(&tx, session)?;
            if session_context["draftRevision"] != stored["contextRevision"] {
                return Err("context_revision_conflict".into());
            }
            if let Some(task_id) = task.as_deref() {
                let expected_hierarchy:Option<String>=tx.query_row("SELECT json_extract(j.input_json,'$.hierarchyContextHash') FROM work_preview_versions v JOIN ai_jobs_v2 j ON j.id=v.generation_job_id WHERE v.preview_id=? AND v.version=?",params![preview,actual],|r|r.get(0)).optional().map_err(|e|e.to_string())?.flatten();
                if let Some(expected_hierarchy) = expected_hierarchy {
                    let hierarchy = super::super::task_hierarchy::context(&tx, task_id)?;
                    let current_hash = assistance::digest(&hierarchy.to_string());
                    // A Capture has no hierarchy before its first Apply. Its
                    // newly promoted Task has an empty hierarchy, which is the
                    // same context, not an independent relationship change.
                    // The applied-ancestor receipt below still proves promotion.
                    let promoted_empty_hierarchy = stored["taskRevision"].is_null()
                        && capture.is_some()
                        && expected_hierarchy == assistance::digest("null")
                        && hierarchy == json!({"parent":null,"siblings":[],"children":[]});
                    if expected_hierarchy != current_hash && !promoted_empty_hierarchy {
                        return Err("context_revision_conflict".into());
                    }
                }
            }
            for reference in list(&stored["references"])? {
                if !source_current(&tx, reference)?
                    || vault::read(vault_root, string(reference, "path")?, "en")
                        .ok()
                        .is_none_or(|v| v["source_hash"] != reference["documentVersion"])
                {
                    return Err("reference_version_unavailable".into());
                }
            }
            // Reapplying an edited draft is safe when the only revision advance was
            // an earlier Apply from its own lineage. Checklist/log changes do not
            // advance the Task definition revision and must stay intact.
            if let Some(task_id) = task.as_deref() {
                let current_revision: i64 = tx.query_row(
                    "SELECT current_revision FROM tasks WHERE id=?", [task_id], |r| r.get(0),
                ).map_err(|e| e.to_string())?;
                if expected != Some(current_revision) {
                    let Some((applied_version, receipt)) = applied_ancestor_receipt(
                        &tx, session, &preview, actual, context, task_id, current_revision,
                    )? else {
                        return Err(format!("head_conflict: currentRevision={current_revision}"));
                    };
                    if applied_version == actual {
                        // An already-adopted exact preview is a no-op, even when
                        // the UI sends a new operation ID after reopening.
                        assistance::record_operation(&tx, &operation, &receipt)?;
                        tx.commit().map_err(|e| e.to_string())?;
                        return Ok(receipt);
                    }
                    expected = Some(current_revision);
                }
            }
            // Legacy versions keep their exact stored bytes/hash. Require an explicit
            // title edit when the full legacy description is too long; never truncate.
            let title = stored["fields"]["title"]
                .as_str()
                .or(stored["fields"]["description"].as_str())
                .unwrap_or("");
            crate::domain::task::validate_title(title)?;
            let mut patch = task_fields(&stored["fields"]);
            if task.is_some() {
                preserve_omitted_task_fields(&mut patch, &stored["omittedPreviewFields"]);
            }
            let payload = if task.is_some() {
                json!({"patch":patch,"expectedTaskRevision":expected})
            } else {
                patch
            };
            let mut result = assistance::apply_proposal_tx(
                &tx,
                if task.is_some() {
                    "task_patch"
                } else {
                    "new_task"
                },
                &payload,
                capture.as_deref(),
                task.as_deref(),
                &chrono::Utc::now().to_rfc3339(),
            )?;
            let applied_task_id = string(&result, "id")?.to_owned();
            apply_completion_checklist(
                &tx, &applied_task_id, &stored["fields"], &stored["omittedPreviewFields"],
            )?;
            // The write acknowledgement includes the same canonical checklist
            // projection as task.get, so switching to Work never shows old data.
            let mut checklist = tx.prepare("SELECT id,body,checked FROM task_checklist_items WHERE task_id=? ORDER BY created_at")
                .map_err(|e| e.to_string())?;
            let checks = checklist.query_map([&applied_task_id], |r| Ok(json!({"id":r.get::<_,String>(0)?,"body":r.get::<_,String>(1)?,"checked":r.get::<_,i64>(2)? != 0})))
                .map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
            drop(checklist);
            result["checklist"] = json!(checks);
            tx.execute("UPDATE refinement_sessions SET state='completed',updated_at=CURRENT_TIMESTAMP WHERE id=?", [session]).map_err(|e|e.to_string())?;
            // Capture sessions retain their source identity; the existing decision record
            // resolves their promoted Task on subsequent refinement turns.
            // Keep the original proposal ID for the first decision (legacy proposal
            // filtering), then preserve a distinct decision for every edited version.
            let first_decided: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM refinement_proposal_decisions WHERE session_id=? AND draft_revision=? AND proposal_id='work-preview')",
                params![session, context], |r| r.get(0),
            ).map_err(|e| e.to_string())?;
            let proposal_id = if first_decided { format!("work-preview:{actual}") } else { "work-preview".to_owned() };
            tx.execute("INSERT INTO refinement_proposal_decisions(id,session_id,draft_revision,proposal_id,decision,result_json,operation_id) VALUES(?,?,?,?,'apply',?,?)",params![id(),session,context,proposal_id,result.to_string(),string(input,"operationId")?]).map_err(|e|e.to_string())?;
            super::super::task_hierarchy::mark_refined(
                &tx,
                string(&result, "id")?,
                result["taskRevision"]
                    .as_i64()
                    .ok_or("invalid task revision")?,
            )?;
            crate::adapters::sqlite::task_repository::sync_linked_sessions_tx(
                &tx,
                string(input, "operationId")?,
                "task.refinement",
                None,
                &chrono::Utc::now().to_rfc3339(),
            )?;
            tx.execute("INSERT INTO reference_interactions(id,preview_id,context_revision,document_id,document_version,section,kind,use_scope,reason,preview_version) SELECT lower(hex(randomblob(16))),preview_id,?,document_id,document_version,section,'adopted',claim_ids_json,'Explicit preview apply',version FROM work_preview_references WHERE preview_id=? AND version=? AND claim_ids_json!='[]'",params![context,preview,actual]).map_err(|e|e.to_string())?;
            tx.execute("UPDATE ai_jobs_v2 SET application_disposition='applied' WHERE id=(SELECT generation_job_id FROM work_preview_versions WHERE preview_id=? AND version=?)",params![preview,actual]).map_err(|e|e.to_string())?;
            crate::adapters::sqlite::task_repository::record_activity_tx(
                &tx,
                "task",
                string(&result, "id")?,
                "refinement",
                string(input, "operationId")?,
                &chrono::Utc::now().to_rfc3339(),
            )?;
            json!({"task":result,"transitionCause":"preview_adopted","version":actual})
        }
        _ => return Err("unsupported reference operation".into()),
    };
    assistance::record_operation(&tx, &operation, &result)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

pub(crate) fn reply_findings(c: &Connection, session: &str) -> Result<Value, String> {
    Ok(json!(rows(c,"SELECT json_object('id',f.id,'priority',f.priority,'summary',f.summary,'references',json(f.reference_ids_json)) FROM work_preview_findings f JOIN work_preview_investigations i ON i.id=f.investigation_id JOIN work_previews p ON p.id=i.preview_id WHERE p.session_id=? AND i.state='completed' AND i.context_revision=p.context_revision AND f.delivered_in_message_id IS NULL AND f.priority IN ('critical','supporting') ORDER BY f.rowid",[session])?))
}
pub(crate) fn deliver_findings_tx(
    tx: &Transaction<'_>,
    session: &str,
    supplied: &Value,
    used: &Value,
    message: &str,
) -> Result<(), String> {
    let used = list(used)?;
    let supplied = list(supplied)?;
    if used
        .iter()
        .any(|id| !supplied.iter().any(|f| f["id"] == *id))
    {
        return Err("invalid_reference_binding".into());
    }
    let owner: Option<(String, i64)> = tx
        .query_row(
            "SELECT id,context_revision FROM work_previews WHERE session_id=?",
            [session],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    for f in supplied {
        let changed=tx.execute("UPDATE work_preview_findings SET delivered_in_message_id=? WHERE id=? AND delivered_in_message_id IS NULL",params![message,string(f,"id")?]).map_err(|e|e.to_string())?;
        if changed == 0 || !used.contains(&f["id"]) {
            continue;
        }
        if let Some((preview, context)) = &owner {
            for r in list(&f["references"])? {
                if !source_current(tx, r)? {
                    return Err("reference_version_unavailable".into());
                }
                tx.execute("INSERT INTO reference_interactions(id,preview_id,context_revision,document_id,document_version,section,kind,use_scope,reason,message_id) VALUES(?,?,?,?,?,?,'used','reply',?,?)",params![id(),preview,context,string(r,"documentId")?,string(r,"documentVersion")?,r["section"].as_str().unwrap_or(""),string(f,"summary")?,message]).map_err(|e|e.to_string())?;
            }
        }
    }
    Ok(())
}

pub(crate) fn mention_draft(c: &Connection, session: &str) -> Result<Value, String> {
    Ok(rows(c,"SELECT result_json FROM task_assistance_operations WHERE json_extract(result_json,'$.kind')='mention_draft' AND json_extract(result_json,'$.sessionId')=? ORDER BY rowid DESC LIMIT 1",[session])?.into_iter().next().unwrap_or_else(||json!({"text":"","mentions":[]})))
}
fn validate_mentions(c: &Connection, mentions: &Value) -> Result<(), String> {
    for mention in list(mentions)? {
        string(mention, "mentionId")?;
        string(mention, "displayLabel")?;
        if !source_current(c, mention)? {
            return Err("invalid_reference_binding".into());
        }
    }
    Ok(())
}
pub(crate) fn save_mention_draft(db: &Path, input: &Value) -> Result<Value, String> {
    let mut c = database::open(db)?;
    let tx = database::immediate_transaction(&mut c)?;
    if let Some(result) = assistance::operation_replay(&tx, input)? {
        return Ok(result);
    }
    let session = string(input, "sessionId")?;
    assistance::ensure_refinement_mutable(&tx, session)?;
    let revision: i64 = tx
        .query_row(
            "SELECT current_draft_revision FROM refinement_sessions WHERE id=?",
            [session],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if input["expectedDraftRevision"]
        .as_i64()
        .is_some_and(|v| v != revision)
    {
        return Err("draft_conflict".into());
    }
    validate_mentions(&tx, &input["mentions"])?;
    let result = json!({"kind":"mention_draft","sessionId":session,"text":input["text"].as_str().unwrap_or(""),"mentions":input["mentions"]});
    assistance::record_operation(&tx, input, &result)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}
pub(crate) fn bind_sent_mentions_tx(
    tx: &Transaction<'_>,
    session: &str,
    mentions: &Value,
) -> Result<(), String> {
    validate_mentions(tx, mentions)?;
    for mention in list(mentions)? {
        tx.execute("INSERT INTO refinement_document_mentions(id,session_id,draft_revision,document_id,document_version,section,display_label,range_anchor_json) SELECT ?,id,current_draft_revision,?,?,?,?,? FROM refinement_sessions WHERE id=?",params![id(),string(mention,"documentId")?,string(mention,"documentVersion")?,mention["section"].as_str().unwrap_or(""),string(mention,"displayLabel")?,mention.to_string(),session]).map_err(|e|e.to_string())?;
        tx.execute("INSERT INTO reference_interactions(id,preview_id,context_revision,document_id,document_version,section,kind) SELECT ?,id,context_revision,?,?,?,'mentioned' FROM work_previews WHERE session_id=?",params![id(),string(mention,"documentId")?,string(mention,"documentVersion")?,mention["section"].as_str().unwrap_or(""),session]).map_err(|e|e.to_string())?;
    }
    let clear = json!({"kind":"mention_draft","sessionId":session,"text":"","mentions":[]});
    tx.execute("INSERT INTO task_assistance_operations(operation_id,payload_hash,result_json) VALUES(?,'sent-mention-draft',?)",params![id(),clear.to_string()]).map_err(|e|e.to_string())?;
    Ok(())
}

pub(crate) fn sent_mention_references(c: &Connection, session: &str) -> Result<Value, String> {
    Ok(json!(rows(c,"SELECT DISTINCT json_object('documentId',u.document_id,'documentVersion',u.source_revision,'section',u.section,'path',u.path,'title',d.title,'excerpt',substr(u.text,1,500),'aspect',u.aspect,'status',u.status,'retrievalRequestHash','explicit_mention') FROM refinement_document_mentions m JOIN vault_search_units u ON u.document_id=m.document_id AND u.source_revision=m.document_version AND u.section=m.section JOIN vault_documents d ON d.path=u.path AND d.source_hash=u.source_revision WHERE m.session_id=? ORDER BY m.rowid DESC LIMIT 16",[session])?))
}

#[cfg(test)]
mod exact_error_tests {
    use super::*;
    fn preview() -> Value {
        json!({"preview":{"description":"Review","background":"","goal":"Review offline","scope":"","nonGoals":"","constraints":[],"completionCriteria":[],"initialApproach":[],"assumptions":[]},"claimSources":[],"optionalInvestigation":{"needed":false,"reason":"None","queries":[],"aspects":[],"filters":{},"requery":null}})
    }
    #[test]
    fn absent_optional_investigation_requires_no_database_or_provider() {
        let nonexistent = Path::new("/nonexistent-preview-investigation");
        let proposal = json!({"optionalInvestigation":{"needed":false,"reason":"No action","queries":[],"aspects":[],"filters":{},"requery":null}});
        schedule_investigation(
            nonexistent,
            nonexistent,
            nonexistent,
            &SemanticEngine::new(None),
            &json!({}),
            &proposal,
            0,
        )
        .unwrap();
    }
    #[test]
    fn new_preview_omits_inferred_assumptions_and_keeps_recorded_ones() {
        let mut value = preview();
        value["preview"]["assumptions"] = json!([
            {"id":"missing","text":"Date not confirmed","basis":"model_inference","sourceClaimIds":[]},
            {"id":"user","text":"Owner explicitly asked to confirm date","basis":"user_context","sourceClaimIds":[]},
            {"id":"source","text":"Recorded dependency pending","basis":"source","sourceClaimIds":["assumptions:source"]}
        ]);
        value["claimSources"] = json!([{"claimId":"assumptions:source"}]);
        retain_recorded_assumptions(&mut value);
        assert_eq!(value["preview"]["assumptions"].as_array().unwrap().len(), 2);
        assert_eq!(value["preview"]["assumptions"][0]["id"], "user");
        assert_eq!(value["preview"]["assumptions"][1]["id"], "source");
        assert_eq!(value["claimSources"][0]["claimId"], "assumptions:source");
    }
    #[test]
    fn a_title_only_response_changes_the_headline_without_overwriting_the_description() {
        let mut value = json!({"preview":{"title":"새 제목 😀"}});
        normalize_response(
            PromptId::WorkPreviewFinalizer,
            &mut value,
            &json!({"context":{"session":{"taskSnapshot":{"title":"Old title","detail":"Keep full detail","outcome":"Keep goal"}}}}),
        );
        validate_output(&value).unwrap();
        let mut patch = task_fields(&value["preview"]);
        preserve_omitted_task_fields(&mut patch, &value["omittedPreviewFields"]);
        assert_eq!(patch["title"], "새 제목 😀");
        assert!(patch.get("detail").is_none());
        assert!(patch.get("outcome").is_none());
    }
    #[test]
    fn exact_text_error_obeys_character_contract_and_identifies_type() {
        let mut value = preview();
        value["preview"]["description"] = json!("가".repeat(4001));
        validate_output(&value).unwrap();
        value["preview"]["description"] = json!("가".repeat(12000));
        validate_output(&value).unwrap();
        value["preview"]["description"] = json!("가".repeat(12001));
        let error = validate_output(&value).unwrap_err();
        assert!(
            error.contains("preview.description") && error.contains("12001"),
            "{error}"
        );
        for wrong in [Value::Null, json!([]), json!({}), json!(false), json!(3)] {
            let mut value = preview();
            value["preview"]["background"] = wrong;
            let error = validate_output(&value).unwrap_err();
            assert!(
                error.contains("preview.background") && error.contains("expected string"),
                "{error}"
            );
        }
    }
    #[test]
    fn exact_text_error_does_not_reject_long_trusted_fallback_or_erase_task() {
        let original = "기존 원문 보존 ".repeat(3000);
        let mut value = json!({"preview":{"goal":"Review"}});
        normalize_response(
            PromptId::WorkPreviewFinalizer,
            &mut value,
            &json!({"context":{"session":{"taskSnapshot":{"detail":original,"outcome":"Existing goal"}}}}),
        );
        validate_output(&value).unwrap();
        assert_eq!(value["preview"]["description"], original);
        let mut patch = task_fields(&value["preview"]);
        preserve_omitted_task_fields(&mut patch, &value["omittedPreviewFields"]);
        assert!(patch.get("detail").is_none());
        assert!(patch.get("title").is_none());
    }
}
