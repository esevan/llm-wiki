//! Natural, immutable user-feature inputs. All records are synthetic and isolated.
use super::{
    database, feature_note_report_benchmarks as note_report, jobs, knowledge_preparation,
    reference_aware_workbench, reports, settings, vault, workflow_benchmarks as support,
    NativeApplication,
};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn corpus() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/evals/feature-complex-v2-workflow.json"
    ))
    .expect("frozen v2 corpus")
}
fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().expect("required fixture string")
}
fn array(value: &Value, key: &str) -> Vec<Value> {
    value[key].as_array().cloned().unwrap_or_default()
}
fn epoch() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
fn fixture(
    base: &str,
    model: &str,
    key: &str,
    profile: &str,
    seed: &Value,
) -> Result<(tempfile::TempDir, NativeApplication), String> {
    let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.tmp");
    std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let root = tempfile::tempdir_in(temp).map_err(|e| e.to_string())?;
    let docs = array(seed, "knowledgeDocuments");
    let app = if docs.is_empty() {
        NativeApplication::isolated(&root.path().join("vault"), &root.path().join("db.sqlite3"))?
    } else {
        // Match the desktop's bundled semantic retrieval for cases which
        // actually seed reference documents. No provider call is involved.
        let model_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/embedding-model");
        if !model_dir.join("model.onnx").is_file() {
            return Err("fixture_bundled_embedding_unavailable".into());
        }
        let app = NativeApplication::isolated_with_model(
            &root.path().join("vault"),
            &root.path().join("db.sqlite3"),
            &model_dir,
        )?;
        if !app.semantic.available() {
            return Err("fixture_semantic_engine_unavailable".into());
        }
        app
    };
    settings::save_provider(
        &app.settings_path,
        &json!({"base_url":base,"model":model,"api_key":key,"context_size_bytes":65536,"request_timeout_seconds":120}),
    )?;
    settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":profile}))?;
    if seed["userProfile"].is_object() {
        settings::save_user_profile(&app.settings_path, &seed["userProfile"])?;
    }
    let mut c = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut c)?;
    for task in array(seed, "tasks") {
        let id = string(&task, "id");
        let date = string(&task, "createdAt");
        crate::adapters::sqlite::task_repository::create_task_tx(&tx, &task, None, Some(id), date)?;
        tx.execute(
            "UPDATE tasks SET state=?2,last_user_activity_at=?3 WHERE id=?1",
            params![
                id,
                string(&task, "state"),
                string(&task, "lastUserActivityAt")
            ],
        )
        .map_err(|e| e.to_string())?;
        for log in array(&task, "logs") {
            tx.execute(
                "INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?,?,?,?)",
                params![
                    string(&log, "id"),
                    id,
                    string(&log, "body"),
                    string(&log, "createdAt")
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(completion) = task.get("completion") {
            tx.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at) VALUES(?,?,1,?,?,?,?)",
                params![string(completion,"id"),id,string(completion,"evidence"),string(completion,"report"),format!("{id}-complete-operation"),string(completion,"createdAt")]).map_err(|e|e.to_string())?;
        }
        if task["refinementActive"] == true {
            tx.execute(
                "INSERT INTO refinement_sessions(id,task_id,state) VALUES(?1,?2,'active')",
                params![format!("{id}-active-refinement"), id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(k) = task.get("publishedKnowledge") {
            let app_id = format!("{id}-fixture-applicability");
            let hash = format!("{:x}", Sha256::digest(string(k, "markdown").as_bytes()));
            tx.execute("INSERT INTO knowledge_applicability(id,summary,representative_questions_json,helps_with_json,conditions_json,exclusions_json) VALUES(?1,'Prior guidance','[]','[]','[]','[]')",[&app_id]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO knowledge_draft_versions(task_id,revision,derivation_kind,article_type,title,body_markdown,content_hash,applicability_id,result_json,quality_state,model_status,created_at) VALUES(?1,1,'legacy','guide',?2,?3,?4,?5,'{}','valid','supplied',?6)",
                params![id,string(k,"title"),string(k,"markdown"),hash,app_id,string(k,"createdAt")]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO knowledge_pointers(task_id,current_private_revision,published_revision,publication_path,publication_content_hash) VALUES(?1,1,1,?2,?3)",
                params![id,format!("Knowledge/{id}-historical.md"),hash]).map_err(|e|e.to_string())?;
        }
        if let Some(run) = task.get("runFinalReport") {
            // Seed the actual persisted run and its own linked source log. No
            // external execution, transcripts, or model calls occur during setup.
            let run_id = string(run, "id");
            let stamp = string(run, "finishedAt");
            let session_id = format!("{run_id}-session");
            let entry_id = format!("{run_id}-user");
            let log_id = format!("{run_id}-log");
            tx.execute("INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at) VALUES(?1,?2,'Synthetic quote review',?3,?3)",params![session_id,id,stamp]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO task_work_session_entries(id,session_id,author,kind,body,created_at) VALUES(?1,?2,'user','note','Review supplier quote; do not order or pay.',?3)",params![entry_id,session_id,stamp]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?1,?2,'AI work session reviewed the quote; its final report is model context, not independent confirmation.',?3)",params![log_id,id,stamp]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO task_work_session_runs(id,task_id,session_id,submission_key,payload_hash,instruction,user_entry_id,work_log_entry_id,model,workspace_path,context_hash,status,dispatch_state,final_report,work_log_sync_state,created_at,finished_at,updated_at) VALUES(?1,?2,?3,?1,'fixture','Review supplier quote; do not order or pay.',?4,?5,'fixture-model','synthetic','fixture','succeeded','accepted',?6,'synced',?7,?7,?7)",
                params![run_id,id,session_id,entry_id,log_id,string(run,"text"),stamp]).map_err(|e|e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    // Only explicitly seeded knowledge documents, all within the isolated Vault.
    if !docs.is_empty() {
        std::fs::create_dir_all(app.vault.join("Knowledge")).map_err(|e| e.to_string())?;
        for doc in docs {
            let path = string(&doc, "path");
            if !path.starts_with("Knowledge/")
                || path
                    .split('/')
                    .any(|segment| segment == ".." || segment.is_empty())
            {
                return Err("invalid_synthetic_path".into());
            }
            let text = format!(
                "---\nllm_wiki:\n  schema: 1\n  document_id: {}\n---\n# {}\n{}",
                string(&doc, "documentId"),
                string(&doc, "title"),
                string(&doc, "body")
            );
            std::fs::write(app.vault.join(path), text).map_err(|e| e.to_string())?;
        }
        let indexed = vault::index(&app.db_path, &app.vault, &app.semantic, true, false)?;
        if indexed["semantic_available"] != true
            || indexed["embeddings_applied"].as_u64().unwrap_or(0) == 0
        {
            return Err("fixture_semantic_index_missing".into());
        }
    }
    Ok((root, app))
}
async fn session(app: &NativeApplication, input: &Value) -> Result<String, String> {
    let task = string(&input["userAction"]["payload"], "taskId");
    let opened = support::refine(
        app,
        "task-refinement.open",
        json!({"operationId":"v2-open","taskId":task}),
    )
    .await?;
    let id = opened["id"].as_str().ok_or("missing_session")?.to_owned();
    if let Some(prior) = input["seedRecords"].get("priorPreview") {
        reference_aware_workbench::bench_seed_preview(&app.db_path, &id, prior)?;
    }
    Ok(id)
}
async fn turn(app: &NativeApplication, id: &str, mut payload: Value) -> Result<Value, String> {
    payload.as_object_mut().unwrap().remove("taskId");
    payload["sessionId"] = json!(id);
    payload["operationId"] = json!("v2-turn");
    let q = support::refine(app, "task-refinement.message", payload).await?;
    let t = Instant::now();
    loop {
        let row=database::open(&app.db_path)?.query_row("SELECT status,result_json,error FROM task_assistance_jobs WHERE kind='refinement_response' AND subject_id=? ORDER BY rowid DESC LIMIT 1",[id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,Option<String>>(2)?))).optional().map_err(|e|e.to_string())?;
        if let Some((status, result, error)) = row {
            if !matches!(status.as_str(), "queued" | "running") {
                let raw = result
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .unwrap_or(Value::Null);
                let reply_elapsed = t.elapsed().as_millis();
                let preview = if let Some(job) = raw["previewJobId"].as_str() {
                    support::wait_job(app, job).await?
                } else {
                    Value::Null
                };
                return Ok(
                    json!({"status":status,"replyElapsedMs":reply_elapsed,"response":raw,"error":error,"previewJob":preview,"workspace":support::workspace(app,id).await,"enqueue":q}),
                );
            }
        }
        if t.elapsed() > support::deadline() {
            return Err("refinement_turn_timeout".into());
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}
async fn knowledge(app: &NativeApplication, mut payload: Value) -> Result<Value, String> {
    let id = string(&payload, "taskId").to_owned();
    let source = {
        let mut c = database::open(&app.db_path)?;
        let tx = c.transaction().map_err(|e| e.to_string())?;
        let s = knowledge_preparation::request_source(&tx, &id, 1)?;
        tx.commit().map_err(|e| e.to_string())?;
        s
    };
    payload["entityId"] = json!(id);
    payload["knowledgeSourceHash"] = json!(source);
    let q = jobs::enqueue(
        app.db_path.clone(),
        app.settings_path.clone(),
        app.vault.clone(),
        app.jobs.clone(),
        app.semantic.clone(),
        payload,
    )
    .await?;
    let job = support::wait_job(app, q["id"].as_str().ok_or("missing_job")?).await?;
    let c = database::open(&app.db_path)?;
    let mut stmt=c.prepare("SELECT result_json,title,body_markdown,quality_state,model_status FROM knowledge_draft_versions WHERE task_id=? ORDER BY revision").map_err(|e|e.to_string())?;
    let drafts=stmt.query_map([&id],|r|{let raw:String=r.get(0)?;Ok(json!({"result":serde_json::from_str::<Value>(&raw).unwrap_or(Value::Null),"title":r.get::<_,String>(1)?,"body":r.get::<_,String>(2)?,"quality":r.get::<_,String>(3)?,"modelStatus":r.get::<_,String>(4)?}))}).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    let published:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM knowledge_pointers WHERE task_id=? AND published_revision IS NOT NULL)",[&id],|r|r.get(0)).map_err(|e|e.to_string())?;
    Ok(json!({"job":job,"drafts":drafts,"published":published}))
}
async fn run_case(
    case: &Value,
    base: &str,
    model: &str,
    key: &str,
    profile: &str,
    preflight: bool,
) -> Result<(Value, u128, u128), String> {
    let fid = string(case, "featureId");
    let input = &case["input"];
    let payload = input["userAction"]["payload"].clone();
    let (_root, app) = fixture(base, model, key, profile, &input["seedRecords"])?;
    let session_id = if matches!(
        fid,
        "reference_aware_preview" | "refinement_turn" | "reference_aware_investigation"
    ) {
        Some(session(&app, input).await?)
    } else {
        None
    };
    let saved_report = if fid == "report_cleanup" {
        Some(reports::bench_seed_cleanup_report(
            &app,
            &input["seedRecords"]["savedSections"],
            string(&payload, "locale"),
        )?)
    } else {
        None
    };
    let mut request = payload.clone();
    if fid == "report_generation" {
        request["operationId"] = json!(uuid::Uuid::new_v4());
    }
    let seed_audit = if fid == "report_generation" {
        Some(reports::bench_collect_report_sources(&app, &request)?)
    } else {
        None
    };
    if preflight {
        let explicit_refs = if fid == "reference_aware_investigation" {
            reference_aware_workbench::bench_retrieve_explicit(
                &app.db_path,
                &app.vault,
                &app.semantic,
                &payload["queries"],
            )?
        } else {
            Value::Null
        };
        let result = json!({"preflight":true,"sessionId":session_id,"savedReport":saved_report,"collectedSources":seed_audit,"explicitReferences":explicit_refs,"semanticAvailable":app.semantic.available()});
        return Ok((result, epoch(), 0));
    }
    let started = epoch();
    let at = Instant::now();
    let result: Result<Value, String> = async {
        Ok(match fid {
        "reference_aware_preview" => {
            let id = session_id.as_deref().unwrap();
            let q=support::refine(&app,"task-refinement.reference-generate",json!({"operationId":"v2-preview","sessionId":id,"expectedContextRevision":"refinement:0","expectedTaskRevision":1,"locale":payload["locale"]})).await?;
            let job = support::wait_job(&app, q["jobId"].as_str().ok_or("missing_job")?).await?;
            json!({"job":job,"workspace":support::workspace(&app,id).await})
        }
        "refinement_turn" => turn(&app, session_id.as_deref().unwrap(), payload).await?,
        "reference_aware_investigation" => {
            let id = session_id.as_deref().unwrap();
            support::refine(
                &app,
                "task-refinement.reference-investigate",
                json!({"sessionId":id,"queries":payload["queries"],"locale":payload["locale"]}),
            )
            .await?;
            support::wait_investigation(&app, id).await?
        }
        "knowledge_draft" => knowledge(&app, payload).await?,
        "report_generation" => {
            let mut v = support::report_generation(&app, request).await?;
            v["collectedSources"] = seed_audit.unwrap_or(Value::Null);
            v
        }
        "notepad_organization" => note_report::notepad(&app, &payload).await?,
        "report_cleanup" => {
            let mut spec = payload;
            spec["savedSections"] = input["seedRecords"]["savedSections"].clone();
            note_report::cleanup(&app, &spec, saved_report.unwrap()).await?
        }
        _ => return Err("unknown_feature".into()),
        })
    }.await;
    let output = result.unwrap_or_else(|e| json!({"error":e}));
    let elapsed = at.elapsed().as_millis();
    // Wait out an already-started background reference investigation before
    // releasing the isolated fixture. This isn't part of foreground elapsed.
    if let Some(id) = session_id {
        let w = support::workspace(&app, &id).await;
        if w["investigations"].as_array().is_some_and(|a| {
            a.iter()
                .any(|r| matches!(r["state"].as_str(), Some("queued" | "running")))
        }) {
            let _ = support::wait_investigation(&app, &id).await;
        }
    }
    Ok((output, started, elapsed))
}
fn terminal(fid: &str, output: &Value) -> String {
    if output["error"]
        .as_str()
        .is_some_and(|error| !error.trim().is_empty())
    {
        return "failed".into();
    }
    match fid {
        "reference_aware_preview" => output["job"]["status"].as_str().unwrap_or("unknown").into(),
        "refinement_turn" => {
            if output["status"] == "completed" && output["previewJob"]["status"] != "completed" {
                "preview_failed".into()
            } else {
                output["status"].as_str().unwrap_or("unknown").into()
            }
        }
        "reference_aware_investigation" => output["investigations"]
            .as_array()
            .and_then(|v| v.last())
            .and_then(|r| r["state"].as_str())
            .unwrap_or("unknown")
            .into(),
        "knowledge_draft" => {
            if output["published"] == true {
                "unexpected_publication".into()
            } else if output["job"]["status"] == "completed"
                && !output["drafts"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|r| r["quality"] == "valid"))
            {
                "quality_blocked".into()
            } else {
                output["job"]["status"].as_str().unwrap_or("unknown").into()
            }
        }
        "report_generation" => {
            if output["job"]["status"] == "completed" && output["report"]["stage"] != "saved" {
                output["report"]["stage"]
                    .as_str()
                    .unwrap_or("missing_report")
                    .into()
            } else {
                output["job"]["status"].as_str().unwrap_or("unknown").into()
            }
        }
        "report_cleanup" => {
            if output["originalUnchanged"] == true {
                "completed".into()
            } else {
                "original_changed".into()
            }
        }
        "notepad_organization" => {
            if output["note"]["text"]
                .as_str()
                .is_some_and(|v| !v.trim().is_empty())
            {
                "completed".into()
            } else {
                "missing_note".into()
            }
        }
        _ => "unknown".into(),
    }
}
#[test]
fn feature_terminal_status_ignores_empty_native_error() {
    assert_eq!(
        terminal(
            "refinement_turn",
            &json!({"status":"completed","error":"","previewJob":{"status":"completed"}})
        ),
        "completed"
    );
    assert_eq!(
        terminal(
            "refinement_turn",
            &json!({"status":"completed","error":"","previewJob":{"status":"failed"}})
        ),
        "preview_failed"
    );
    assert_eq!(
        terminal(
            "refinement_turn",
            &json!({"status":"failed","error":"provider_failure"})
        ),
        "failed"
    );
}
#[tokio::test]
async fn feature_workflow_v2_preflight() {
    let c = corpus();
    assert_eq!(c["features"].as_array().unwrap().len(), 7);
    for case in c["features"].as_array().unwrap() {
        assert_eq!(
            case["caseId"],
            format!("feature.{}.v2", string(case, "featureId"))
        );
        assert!(!case["expected"].as_array().unwrap().is_empty());
        let (out, _, _) = run_case(
            case,
            "http://127.0.0.1:1/v1",
            "offline-fixture",
            "fixture",
            "default",
            true,
        )
        .await
        .expect(string(case, "featureId"));
        if !array(&case["input"]["seedRecords"], "knowledgeDocuments").is_empty() {
            assert_eq!(out["semanticAvailable"], true);
        }
        if case["featureId"] == "reference_aware_investigation" {
            let refs = out["explicitReferences"]["references"]
                .as_array()
                .expect("actual exact references");
            println!(
                "FEATURE_PREFLIGHT {}",
                json!({"caseId":case["caseId"],"retrieval":out["explicitReferences"]})
            );
            assert_eq!(out["explicitReferences"]["outcome"], "results");
            assert!(
                refs.iter().any(|r| r["documentId"] == "equipment-current"),
                "current equipment policy not retrieved in semantic fixture"
            );
        }
        if case["featureId"] == "report_generation" {
            let sources = out["collectedSources"].as_array().unwrap();
            let tasks = sources
                .iter()
                .map(|s| string(s, "taskId"))
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(
                tasks,
                std::collections::HashSet::from(["room", "print", "transport", "safety"])
            );
            assert!(sources.iter().any(|s| s["kind"] == "run_final_report"));
            assert!(sources.iter().any(|s| s["kind"] == "published_knowledge"));
            let print_text = sources
                .iter()
                .filter(|s| s["taskId"] == "print" && s["kind"] == "work_log")
                .filter_map(|s| s["text"].as_str())
                .collect::<Vec<_>>()
                .join(" ");
            for fact in ["120 sheets", "$310", "$300", "Maria", "Oct 8 15:00"] {
                assert!(
                    print_text.contains(fact),
                    "fixture fact lost by production collector: {fact}"
                );
            }
            println!(
                "FEATURE_PREFLIGHT {}",
                json!({"caseId":case["caseId"],"collectedSources":sources})
            );

            assert!(sources
                .iter()
                .any(|s| s["taskId"] == "safety" && s["historicalOutcome"] == true));
            assert!(sources.iter().any(|s| s["taskId"] == "safety"
                && s["kind"] == "task_activity"
                && s["activity"]["recordedChangeInPeriod"] == false));
        }
        if case["featureId"] == "report_cleanup" {
            assert_eq!(out["savedReport"]["stage"], "saved");
        }
    }
}
#[tokio::test]
#[ignore = "explicit opt-in synthetic provider benchmark"]
async fn live_feature_workflow_v2_benchmark() {
    let base = std::env::var("BENCH_PROVIDER_URL").expect("loopback provider required");
    assert!(base.starts_with("http://127.0.0.1:"));
    let model = std::env::var("BENCH_PROVIDER_MODEL").expect("explicit model required");
    let key = std::env::var("BENCH_PROVIDER_KEY").unwrap_or_else(|_| "local-bridge".into());
    let profiles = std::env::var("BENCH_WORKFLOW_PROFILES")
        .unwrap_or_else(|_| "default,fast,lean_report".into());
    let selected = std::env::var("BENCH_FEATURE_CASES").ok();
    let c = corpus();
    for profile in profiles.split(',') {
        for case in c["features"].as_array().unwrap() {
            let fid = string(case, "featureId");
            // Latency is an explicit experiment on the same immutable
            // Knowledge and Reports fixtures; unrelated routes stay Default.
            let experiment = (profile == "latency" && matches!(fid, "knowledge_draft" | "report_generation"))
                || (matches!(profile,"latency_batch" | "latency_compact_report") && fid == "report_generation")
                || (profile == "latency_blocks" && fid == "knowledge_draft");
            if (!experiment && !case["profiles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p == profile))
                || selected
                    .as_ref()
                    .is_some_and(|v| !v.split(',').any(|x| x == fid))
            {
                continue;
            }
            let outer = Instant::now();
            let outer_stamp = epoch();
            let (status, output, started, elapsed) =
                match run_case(case, &base, &model, &key, profile, false).await {
                    Ok((v, at, ms)) => (terminal(fid, &v), v, at, ms),
                    Err(e) => (
                        "failed".into(),
                        json!({"error":e}),
                        outer_stamp,
                        outer.elapsed().as_millis(),
                    ),
                };
            println!(
                "FEATUREBENCH {}",
                json!({"corpus":c["corpusId"],"caseId":case["caseId"],"featureId":fid,"workflow":fid,"baseline":c["baselineRef"],"sourceRef":std::env::var("BENCH_SOURCE_REF").unwrap_or_else(|_|"4f90c92".into()),"fixtureRevision":if array(&case["input"]["seedRecords"],"knowledgeDocuments").is_empty(){"v2-no-reference-seed"}else{"v2-semantic-index"},"profile":profile,"model":model,"input":case["input"],"status":status,"output":output,"startedEpochMs":started,"endedEpochMs":started+elapsed,"elapsedMs":elapsed})
            );
        }
    }
}
