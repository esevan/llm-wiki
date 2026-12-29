//! Opt-in live benchmark, synthetic fixture only. No personal work or settings.
use super::{
    database, jobs, knowledge_preparation, reference_aware_workbench, semantic::SemanticEngine,
    settings, task_assistance, vault, NativeApplication, NativeOperation,
};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn corpus() -> &'static Value {
    static CORPUS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CORPUS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../tests/evals/workflow-complex-v1.json"
        ))
        .expect("pinned workflow corpus")
    })
}
fn fact(key: &str) -> &'static str {
    corpus()["scenario"][key].as_str().expect("fixture field")
}
#[test]
fn workflow_corpus_is_held_out_and_pins_six_native_routes() {
    assert_eq!(corpus()["baselineRef"], "2cd91c9");
    assert_eq!(corpus()["purpose"], "held-out-evaluation-only");
    assert_eq!(corpus()["cases"].as_array().unwrap().len(), 6);
    assert!(corpus()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .all(
            |case| case["expected"].as_array().is_some_and(|v| !v.is_empty())
                && case["inputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|k| corpus()["scenario"][k.as_str().unwrap()].is_string())
        ));
}
fn epoch() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
fn emit(
    model: &str,
    profile: &str,
    case: &str,
    start: (Instant, u128),
    input: Value,
    status: &str,
    output: Value,
) {
    let case_id = corpus()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["workflow"].as_str() == Some(case))
        .unwrap()["id"]
        .clone();
    let pinned = include_str!("../../../tests/evals/workflow-complex-v1.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("pinned evaluation case"))
        .find(|row| row["caseId"] == case_id)
        .expect("pinned case id");
    let mut normalized = input.clone();
    if let Some(request) = normalized.get_mut("request").and_then(Value::as_object_mut) {
        request.remove("operationId");
    }
    assert_eq!(normalized, pinned["input"], "fixture drift: {case}");
    println!(
        "WORKBENCH {}",
        json!({"corpus":"complex-workshop-v1","caseId":case_id,"baselineRef":"2cd91c9","baseline":"2cd91c9","sourceRef":std::env::var("BENCH_SOURCE_REF").unwrap_or_else(|_|"2cd91c9".into()),"model":model,"profile":profile,"workflow":case,"status":status,"startedEpochMs":start.1,"endedEpochMs":epoch(),"elapsedMs":start.0.elapsed().as_millis(),"input":input,"output":output})
    );
}
fn start() -> (Instant, u128) {
    (Instant::now(), epoch())
}
fn deadline() -> Duration {
    Duration::from_secs(
        std::env::var("BENCH_WORKFLOW_TIMEOUT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(180),
    )
}
fn selected(name: &str) -> bool {
    std::env::var("BENCH_WORKFLOW_CASES")
        .map(|s| s.split(',').any(|x| x == name))
        .unwrap_or(true)
}
fn fixture(
    base: &str,
    model: &str,
    key: &str,
    profile: &str,
) -> (tempfile::TempDir, NativeApplication) {
    let temp = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".tmp");
    std::fs::create_dir_all(&temp).unwrap();
    let root = tempfile::tempdir_in(temp).unwrap();
    let app =
        NativeApplication::isolated(&root.path().join("vault"), &root.path().join("db.sqlite3"))
            .unwrap();
    settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":model,"api_key":key,"context_size_bytes":65536,"request_timeout_seconds":deadline().as_secs().min(120)})).unwrap();
    settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":profile})).unwrap();
    std::fs::create_dir_all(app.vault.join("Knowledge")).unwrap();
    std::fs::write(app.vault.join("Knowledge/workshop-policy.md"), fact("doc")).unwrap();
    vault::index(
        &app.db_path,
        &app.vault,
        &SemanticEngine::new(None),
        false,
        false,
    )
    .unwrap();
    (root, app)
}
fn add_task(app: &NativeApplication, id: &str, completed: bool) {
    let mut c = database::open(&app.db_path).unwrap();
    let tx = database::immediate_transaction(&mut c).unwrap();
    crate::adapters::sqlite::task_repository::create_task_tx(&tx,&json!({"title":fact("title"),"detail":fact("capture"),"outcome":"Reviewable planning handoff; purchasing remains blocked.","scope":"Catering planning, venue and dietary confirmation","nonGoals":"Do not place order or pay without finance written approval","validationCriteria":"36 confirmed attendees; latest cost cap and quotation; clear next actions and approval gate"}),None,Some(id),"2026-09-24").unwrap();
    if completed {
        tx.execute(
            "UPDATE tasks SET state='completed',last_user_activity_at='2026-09-30' WHERE id=?",
            [id],
        )
        .unwrap();
        for (n, body, day) in [
            (1, fact("log1"), "2026-09-24"),
            (2, fact("log2"), "2026-09-29"),
            (3, fact("log3"), "2026-09-30"),
        ] {
            tx.execute(
                "INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?,?,?,?)",
                params![format!("{id}-log{n}"), id, body, day],
            )
            .unwrap();
        }
        tx.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at) VALUES(?,?,1,?,?,?,'2026-09-30')",params![format!("{id}-complete"),id,fact("log3"),fact("completion"),format!("{id}-op")]).unwrap();
    }
    tx.commit().unwrap();
}
async fn native(app: &NativeApplication, name: &str, input: Value) -> Result<Value, String> {
    let r = app
        .execute_workflow(NativeOperation {
            name: name.into(),
            input,
        })
        .await;
    if (200..300).contains(&r.status) {
        Ok(r.body)
    } else {
        Err(format!("native_http_{}: {}", r.status, r.body))
    }
}
async fn refine(app: &NativeApplication, name: &str, input: Value) -> Result<Value, String> {
    task_assistance::execute_with_registry(
        &app.db_path,
        &app.settings_path,
        &app.vault,
        app.semantic.clone(),
        app.jobs.clone(),
        name,
        &input,
    )
    .await
}
async fn open(app: &NativeApplication) -> String {
    add_task(app, "workshop", false);
    refine(
        app,
        "task-refinement.open",
        json!({"operationId":"open","taskId":"workshop"}),
    )
    .await
    .unwrap()["id"]
        .as_str()
        .unwrap()
        .into()
}
async fn wait_job(app: &NativeApplication, id: &str) -> Result<Value, String> {
    let t = Instant::now();
    loop {
        let job = jobs::get(&app.db_path, id)?;
        if !matches!(
            job["status"].as_str(),
            Some("queued" | "running" | "retryable")
        ) {
            return Ok(job);
        }
        if t.elapsed() > deadline() {
            app.jobs.cancel(id);
            return Err("timeout".into());
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}
async fn workspace(app: &NativeApplication, id: &str) -> Value {
    refine(
        app,
        "task-refinement.reference-workspace",
        json!({"sessionId":id}),
    )
    .await
    .unwrap_or_else(|e| json!({"error":e}))
}
async fn generate(app: &NativeApplication, session: &str) -> Result<Value, String> {
    let q=refine(app,"task-refinement.reference-generate",json!({"operationId":"baseline-preview","sessionId":session,"expectedContextRevision":"refinement:0","expectedTaskRevision":1,"locale":"en"})).await?;
    let job = wait_job(app, q["jobId"].as_str().ok_or("missing_job")?).await?;
    Ok(json!({"job":job,"workspace":workspace(app,session).await}))
}
async fn wait_investigation(app: &NativeApplication, session: &str) -> Result<Value, String> {
    let t = Instant::now();
    loop {
        let w = workspace(app, session).await;
        if let Some(last) = w["investigations"].as_array().and_then(|a| a.last()) {
            if !matches!(last["state"].as_str(), Some("queued" | "running")) {
                return Ok(w);
            }
        }
        if t.elapsed() > deadline() {
            return Err("investigation_timeout".into());
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}
async fn turn(app: &NativeApplication, session: &str) -> Result<Value, String> {
    let q=refine(app,"task-refinement.message",json!({"operationId":"turn","sessionId":session,"message":fact("followup"),"locale":"en","autoReview":false})).await?;
    let t = Instant::now();
    loop {
        let row=database::open(&app.db_path)?.query_row("SELECT status,result_json,error FROM task_assistance_jobs WHERE kind='refinement_response' AND subject_id=? ORDER BY rowid DESC LIMIT 1",[session],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<String>>(2)?))).optional().map_err(|e|e.to_string())?;
        if let Some((status, result, error)) = row {
            if !matches!(status.as_str(), "queued" | "running") {
                let raw: Value = result
                    .and_then(|r| serde_json::from_str(&r).ok())
                    .unwrap_or(Value::Null);
                let reply_elapsed = t.elapsed().as_millis();
                let preview = if let Some(id) = raw["previewJobId"].as_str() {
                    wait_job(app, id).await?
                } else {
                    Value::Null
                };
                return Ok(
                    json!({"status":status,"replyElapsedMs":reply_elapsed,"response":raw,"error":error,"previewJob":preview,"workspace":workspace(app,session).await,"enqueue":q}),
                );
            }
        }
        if t.elapsed() > deadline() {
            return Err("refinement_turn_timeout".into());
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}
fn status_of_job(output: &Value) -> String {
    output["job"]["status"].as_str().unwrap_or("unknown").into()
}
fn report_request() -> Value {
    let mut request = corpus()["reportRequest"].clone();
    request["operationId"] = json!(uuid::Uuid::new_v4());
    request
}
async fn report_generation(app: &NativeApplication, request: Value) -> Result<Value, String> {
    let id = request["operationId"]
        .as_str()
        .ok_or("invalid_operation_id")?;
    native(app, "report.generate", request.clone()).await?;
    let job = wait_job(app, id).await?;
    let output = native(app, "report.status", json!({"reportId":id})).await?;
    Ok(json!({"job":job,"report":output}))
}
async fn knowledge(app: &NativeApplication) -> Result<Value, String> {
    add_task(app, "workshop", true);
    let source = {
        let mut c = database::open(&app.db_path)?;
        let tx = c.transaction().map_err(|e| e.to_string())?;
        let source = knowledge_preparation::request_source(&tx, "workshop", 1)?;
        tx.commit().map_err(|e| e.to_string())?;
        source
    };
    let q=jobs::enqueue(app.db_path.clone(),app.settings_path.clone(),app.vault.clone(),app.jobs.clone(),app.semantic.clone(),json!({"taskKind":"knowledge_draft","entityType":"tasks","entityId":"workshop","taskId":"workshop","expectedTaskRevision":1,"locale":"en","knowledgeSourceHash":source})).await?;
    let job = wait_job(app, q["id"].as_str().ok_or("missing_job")?).await?;
    let rows: Vec<Value> = {
        let c = database::open(&app.db_path)?;
        let mut stmt=c.prepare("SELECT result_json,title,body_markdown,quality_state,model_status FROM knowledge_draft_versions WHERE task_id='workshop' ORDER BY revision").map_err(|e|e.to_string())?;
        let arr=stmt.query_map([],|r|{let raw:String=r.get(0)?;Ok(json!({"result":serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null),"title":r.get::<_,String>(1)?,"body":r.get::<_,String>(2)?,"quality":r.get::<_,String>(3)?,"modelStatus":r.get::<_,String>(4)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
        arr
    };
    Ok(
        json!({"job":job,"drafts":rows,"publicationDirectoryPresent":app.vault.join("Knowledge").read_dir().map(|d|d.count()>1).unwrap_or(false)}),
    )
}
#[tokio::test]
#[ignore = "uses a live local provider; explicit opt-in"]
async fn live_complex_workflow_benchmark() {
    let base = std::env::var("BENCH_PROVIDER_URL").expect("local provider required");
    assert!(base.starts_with("http://127.0.0.1:"));
    let model = std::env::var("BENCH_PROVIDER_MODEL").expect("explicit model required");
    let key = std::env::var("BENCH_PROVIDER_KEY").unwrap_or_else(|_| "local-benchmark".into());
    let profiles =
        std::env::var("BENCH_WORKFLOW_PROFILES").unwrap_or_else(|_| "default,fast".into());
    for profile in profiles.split(',') {
        if selected("reference_aware_preview") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            let session = open(&app).await;
            let at = start();
            let input = json!({"title":fact("title"),"capture":fact("capture"),"knowledgeDocument":fact("doc")});
            match generate(&app, &session).await {
                Ok(v) => {
                    let status = status_of_job(&v);
                    emit(
                        &model,
                        profile,
                        "reference_aware_preview",
                        at,
                        input,
                        &status,
                        v,
                    );
                }
                Err(e) => emit(
                    &model,
                    profile,
                    "reference_aware_preview",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
            // Drain the speculative background branch before the next measured request.
            let w = workspace(&app, &session).await;
            if w["investigations"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
            {
                let _ = wait_investigation(&app, &session).await;
            }
        }
        if selected("refinement_turn") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            let session = open(&app).await;
            let at = start();
            let input = json!({"title":fact("title"),"capture":fact("capture"),"followup":fact("followup"),"knowledgeDocument":fact("doc")});
            match turn(&app, &session).await {
                Ok(v) => {
                    let status =
                        if v["status"] == "completed" && v["previewJob"]["status"] != "completed" {
                            "preview_failed".into()
                        } else {
                            v["status"].as_str().unwrap_or("unknown").to_owned()
                        };
                    emit(&model, profile, "refinement_turn", at, input, &status, v);
                }
                Err(e) => emit(
                    &model,
                    profile,
                    "refinement_turn",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
            let w = workspace(&app, &session).await;
            if w["investigations"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
            {
                let _ = wait_investigation(&app, &session).await;
            }
        }
        // These routes have identical mappings in both profiles: benchmark once.
        if profile != "default" {
            continue;
        }
        if selected("reference_aware_investigation") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            let session = open(&app).await;
            reference_aware_workbench::bench_seed_preview(&app.db_path,&session,&json!({"title":fact("title"),"description":fact("capture"),"background":"Earlier 48-meal quote superseded","goal":"Get confirmed quote and dietary labels","scope":"Planning only","nonGoals":"No order or payment","constraints":["Finance written approval required","Maximum $720 including fees and tax"],"completionCriteria":["Written quote and confirmed dietary overlap"],"initialApproach":["Query workshop catering approval policy"],"assumptions":[]})).unwrap();
            let input = json!({"title":fact("title"),"capture":fact("capture"),"knowledgeDocument":fact("doc"),"query":"workshop catering approval policy"});
            let at = start();
            let q=refine(&app,"task-refinement.reference-investigate",json!({"sessionId":session,"queries":["workshop catering approval policy"] ,"locale":"en"})).await;
            let result = match q {
                Ok(_) => wait_investigation(&app, &session).await,
                Err(e) => Err(e),
            };
            match result {
                Ok(v) => {
                    let status = v["investigations"]
                        .as_array()
                        .and_then(|a| a.last())
                        .and_then(|r| r["state"].as_str())
                        .unwrap_or("unknown")
                        .to_owned();
                    emit(
                        &model,
                        profile,
                        "reference_aware_investigation",
                        at,
                        input,
                        &status,
                        v,
                    );
                }
                Err(e) => emit(
                    &model,
                    profile,
                    "reference_aware_investigation",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
        }
        if selected("knowledge_draft") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            let at = start();
            let input = json!({"title":fact("title"),"capture":fact("capture"),"logs":[fact("log1"),fact("log2"),fact("log3")],"completion":fact("completion")});
            match knowledge(&app).await {
                Ok(v) => {
                    let mut status = status_of_job(&v);
                    if status == "completed"
                        && !v["drafts"]
                            .as_array()
                            .is_some_and(|rows| rows.iter().any(|r| r["quality"] == "valid"))
                    {
                        status = "quality_blocked".into();
                    }
                    emit(&model, profile, "knowledge_draft", at, input, &status, v);
                }
                Err(e) => emit(
                    &model,
                    profile,
                    "knowledge_draft",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
        }
        if selected("report_task") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            let at = start();
            let request = report_request();
            let input = json!({"request":request,"title":fact("title"),"capture":fact("capture"),"logs":[fact("log1"),fact("log2"),fact("log3")],"completion":fact("completion")});
            let result = super::reports::bench_report_task(
                &app.settings_path,
                &request,
                fact("title"),
                &[
                    fact("capture"),
                    fact("log1"),
                    fact("log2"),
                    fact("log3"),
                    fact("completion"),
                ],
            )
            .await;
            match result {
                Ok(v) => emit(&model, profile, "report_task", at, input, "completed", v),
                Err(e) => emit(
                    &model,
                    profile,
                    "report_task",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
        }
        if selected("report_generation") {
            let (_root, app) = fixture(&base, &model, &key, profile);
            add_task(&app, "workshop", true);
            let at = start();
            let request = report_request();
            let input = json!({"request":request,"title":fact("title"),"capture":fact("capture"),"logs":[fact("log1"),fact("log2"),fact("log3")],"completion":fact("completion")});
            match report_generation(&app, request).await {
                Ok(v) => {
                    let status = status_of_job(&v);
                    emit(&model, profile, "report_generation", at, input, &status, v);
                }
                Err(e) => emit(
                    &model,
                    profile,
                    "report_generation",
                    at,
                    input,
                    "failed",
                    json!({"error":e}),
                ),
            }
        }
    }
}
