//! V2 raw user inputs, independent seed records and immutable synthetic assets.
//! No expected/reference answers are supplied to a provider.
use super::*;
use crate::native::knowledge_distillation as kd;

const IDS: &str = "capture_intake,task_conflict_review,image_summary,work_log_localization,task_history_distillation,knowledge_revision";
const ASSETS: &[(&str, &[u8])] = &[
    (
        "capture-calendar.png",
        include_bytes!("../../../../tests/evals/assets/v2-additional/capture-calendar.png"),
    ),
    (
        "capture-room-email.png",
        include_bytes!("../../../../tests/evals/assets/v2-additional/capture-room-email.png"),
    ),
    (
        "venue-quote.png",
        include_bytes!("../../../../tests/evals/assets/v2-additional/venue-quote.png"),
    ),
    (
        "print-quote.png",
        include_bytes!("../../../../tests/evals/assets/v2-additional/print-quote.png"),
    ),
];
fn manifest() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/evals/feature-complex-v2-additional.json"
    ))
    .expect("v2 additional manifest")
}
fn v2case(id: &str) -> Value {
    manifest()["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["featureId"] == id)
        .expect("v2 feature ID")
        .clone()
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(bytes))
}
fn images(input: &Value) -> Result<Vec<Value>, String> {
    input["assets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|spec| {
            let path = Path::new(spec["path"].as_str().ok_or("asset path missing")?);
            let name = path
                .file_name()
                .and_then(|x| x.to_str())
                .ok_or("asset name missing")?;
            let bytes = ASSETS
                .iter()
                .find(|(n, _)| *n == name)
                .ok_or("unregistered asset")?
                .1;
            if spec["sha256"] != digest(bytes) {
                return Err(format!("asset hash mismatch: {name}"));
            }
            Ok(json!({"name":name,"mediaType":spec["mediaType"],"data":STANDARD.encode(bytes)}))
        })
        .collect()
}
fn arg<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key]
        .as_str()
        .ok_or_else(|| format!("fixture missing {key}"))
}
fn payload(input: &Value, id: &str) -> Value {
    let mut p = input["userAction"]["payload"].clone();
    p["operationId"] = json!(format!("v2-{id}"));
    p["locale"] = input["userAction"]["locale"].clone();
    p
}
fn create_seed_task(app: &NativeApplication, seed: &Value) -> Result<(), String> {
    let mut c = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut c)?;
    crate::adapters::sqlite::task_repository::create_task_tx(
        &tx,
        &seed["task"],
        None,
        Some("fixture-task"),
        arg(&seed["task"], "createdAt")?,
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    if let Some(rev) = seed.get("taskRevision") {
        // Run the real task revision mutation, then pin only synthetic timestamps.
        crate::application::task_service::TaskApplicationService::new(&app.db_path).execute("task.revision",&json!({"operationId":"v2-fixture-revision","taskId":"fixture-task","expectedTaskRevision":1,"patch":rev["patch"]}))?;
        let c = database::open(&app.db_path)?;
        c.execute(
            "UPDATE task_revisions SET created_at=? WHERE task_id='fixture-task' AND revision=2",
            [arg(rev, "createdAt")?],
        )
        .map_err(|e| e.to_string())?;
        c.execute(
            "UPDATE tasks SET last_user_activity_at=? WHERE id='fixture-task'",
            [arg(rev, "createdAt")?],
        )
        .map_err(|e| e.to_string())?;
    }
    let c = database::open(&app.db_path)?;
    for w in seed["workLogs"].as_array().into_iter().flatten() {
        c.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?,'fixture-task',?,?)",params![arg(w,"id")?,arg(w,"body")?,arg(w,"createdAt")?]).map_err(|e|e.to_string())?;
    }
    for d in seed["decisions"].as_array().into_iter().flatten() {
        c.execute("INSERT INTO task_decisions(id,task_id,task_revision,kind,payload_json,operation_id,created_at) SELECT ?,id,current_revision,?,?,?,? FROM tasks WHERE id='fixture-task'",params![arg(d,"id")?,arg(d,"kind")?,json!({"body":d["body"]}).to_string(),format!("v2-decision-{}",arg(d,"id")?),arg(d,"createdAt")?]).map_err(|e|e.to_string())?;
    }
    for doc in seed["vaultDocuments"].as_array().into_iter().flatten() {
        let path = app.vault.join(arg(doc, "path")?);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(path, arg(doc, "body")?).map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn task_head(app: &NativeApplication) -> Result<(i64, String), String> {
    database::open(&app.db_path)?.query_row("SELECT t.current_revision,r.content_hash FROM tasks t JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision WHERE t.id='fixture-task'",[],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())
}
fn seed_run(app: &NativeApplication, run: &Value) -> Result<Value, String> {
    let mut c = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut c)?;
    let run_id = arg(run, "id")?;
    let session = arg(run, "sessionId")?;
    let work_log = arg(run, "workLogId")?;
    let created = arg(run, "createdAt")?;
    let finished = arg(run, "finishedAt")?;
    let instruction = arg(run, "instruction")?;
    let report = arg(run, "finalReport")?;
    tx.execute("INSERT INTO task_work_sessions(id,task_id,title,created_at,updated_at) VALUES(?,'fixture-task','Compare AV quotes',?,?)",params![session,created,finished]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO task_work_session_entries(id,session_id,author,kind,body,created_at) VALUES('history-instruction',?,'user','note',?,?)",params![session,instruction,created]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES(?,'fixture-task',?,?)",params![work_log,report,finished]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO task_work_session_runs(id,task_id,session_id,submission_key,payload_hash,instruction,user_entry_id,work_log_entry_id,model,workspace_path,context_hash,status,dispatch_state,final_report,work_log_sync_state,created_at,finished_at,updated_at) VALUES(?,'fixture-task',?,'v2-history-run-op','fixture',?,'history-instruction',?,'synthetic-recorded-provider','/synthetic','fixture',?,'accepted',?,'synced',?,?,?)",params![run_id,session,instruction,work_log,arg(run,"status")?,report,created,finished,finished]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO task_work_session_run_logs(run_id,work_log_entry_id,sync_state,created_at,updated_at) VALUES(?,?,'synced',?,?)",params![run_id,work_log,created,finished]).map_err(|e|e.to_string())?;
    for item in run["completedItems"].as_array().unwrap() {
        tx.execute("INSERT INTO task_work_session_run_items(run_id,provider_item_id,provider_order,kind,status,content_json,created_at,completed_at) VALUES(?,?,?,?,'completed',?,?,?)",params![run_id,arg(item,"id")?,item["order"].as_i64().unwrap(),arg(item,"kind")?,item["content"].to_string(),arg(item,"createdAt")?,arg(item,"createdAt")?]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    // Actual native manifest construction; prove which source types are visible.
    crate::application::task_execution_service::TaskExecutionApplicationService::new(&app.db_path)
        .distillation_job_input(run_id, "en")
}
fn seed_knowledge(app: &NativeApplication, seed: &Value) -> Result<Value, String> {
    let mut c = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut c)?;
    let completion = &seed["completion"];
    tx.execute("UPDATE tasks SET state='completed',completed_at=?,last_user_activity_at=? WHERE id='fixture-task'",params![arg(completion,"createdAt")?,arg(completion,"createdAt")?]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO task_completions(id,task_id,task_revision,evidence,report,operation_id,created_at) VALUES(?,'fixture-task',1,?,?,'v2-completion',?)",params![arg(completion,"id")?,arg(completion,"evidence")?,arg(completion,"report")?,arg(completion,"createdAt")?]).map_err(|e|e.to_string())?;
    let snapshot = kd::capture_snapshot_tx(&tx, "fixture-task", 1, "en")?;
    let title = arg(&seed["task"], "title")?;
    let mut last = Value::Null;
    for prior in seed["priorDrafts"].as_array().unwrap() {
        let source = json!({"type":"task_revision","id":"fixture-task","revision":"1","locator":"definition","quote":title});
        let generation = json!({"article":{"type":"concept","title":title,"bodyMarkdown":arg(prior,"bodyMarkdown")?,"finalOutcomes":[],"applicability":{"summary":title,"representativeQuestions":["Which venue is preferred?"],"helpsWith":[title],"conditions":[],"exclusions":[],"sourceRefs":[source]},"claimBindings":[{"claimId":"initial","statement":title,"epistemicState":"reported","sourceRefs":[source]}],"assumptionBindings":[]},"ideas":[],"qualityFindings":[]});
        let prepared = kd::prepared(
            snapshot.clone(),
            serde_json::from_value(generation).map_err(|e| e.to_string())?,
            "enhanced",
            "",
        )?;
        last = kd::append_generated_tx(&tx, &prepared)?;
        if last["draftRevision"] != prior["revision"] {
            return Err("fixture revision mismatch".into());
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(json!({"saved":last,"snapshotHash":snapshot["generationSnapshotHash"]}))
}
fn current_base(app: &NativeApplication) -> Result<(i64, String, Option<i64>), String> {
    database::open(&app.db_path)?.query_row("SELECT p.current_private_revision,v.content_hash,p.published_revision FROM knowledge_pointers p JOIN knowledge_draft_versions v ON v.task_id=p.task_id AND v.revision=p.current_private_revision WHERE p.task_id='fixture-task'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|e|e.to_string())
}
fn setup(app: &NativeApplication, id: &str, input: &Value) -> Result<Value, String> {
    let _ = images(input)?;
    let seed = &input["seedRecords"];
    if seed.get("task").is_some() {
        create_seed_task(app, seed)?;
    }
    match id {
        "task_history_distillation" => seed_run(app, &seed["terminalRun"]),
        "knowledge_revision" => seed_knowledge(app, seed),
        _ => Ok(Value::Null),
    }
}
type Outcome = (String, Value, Vec<String>);
fn terminal_status(job: &Value) -> String {
    job["status"].as_str().unwrap_or("unknown").into()
}
fn capture_invariants(app: &NativeApplication, id: &str, request: &Value) -> Result<Value, String> {
    let c = database::open(&app.db_path)?;
    let stored = crate::adapters::sqlite::input_images::get_all(&c, true, id)?;
    let expected = &request["images"];
    let retained: Vec<_> = stored
        .iter()
        .map(|i| digest(&STANDARD.decode(i["data"].as_str().unwrap()).unwrap()))
        .collect();
    let supplied: Vec<_> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|i| digest(&STANDARD.decode(i["data"].as_str().unwrap()).unwrap()))
        .collect();
    let source: String = c
        .query_row("SELECT text FROM captures WHERE id=?", [id], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(
        json!({"sourceTextUnchanged":source==request["text"].as_str().unwrap(),"attachmentDigestsMatch":retained==supplied,"attachmentDigests":retained}),
    )
}
async fn capture(app: &NativeApplication, input: &Value) -> Result<Outcome, String> {
    let mut request = payload(input, "capture");
    request["images"] = json!(images(input)?);
    let created = native(app, "capture.create", request.clone()).await?;
    let id = arg(&created, "id")?;
    let job = wait_job(
        app,
        created
            .pointer("/distillation/jobId")
            .and_then(Value::as_str)
            .ok_or("missing job")?,
    )
    .await?;
    let board = native(app, "workbench.get", json!({"locale":request["locale"]})).await?;
    let mut card = board["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|x| x["items"].as_array().into_iter().flatten())
        .find(|i| i["id"] == id)
        .ok_or("capture card missing")?
        .clone();
    // Avoid writing raw image bytes in output; exact hashes are established by invariants.
    if let Some(source) = card
        .pointer_mut("/captureDistillation/source/images")
        .and_then(Value::as_array_mut)
    {
        for i in source {
            if i.get("data").is_some() {
                i["data"] = json!("<pinned asset>");
            }
        }
    }
    let invariants = capture_invariants(app, id, &request)?;
    Ok((
        terminal_status(&job),
        json!({"card":card,"job":job,"invariants":invariants}),
        vec![],
    ))
}
/// Use the exact same frozen multimodal fixture for offline transport regression.
pub(super) async fn capture_fixture_for_transport(app: &NativeApplication) -> Result<Outcome, String> {
    let case = v2case("capture_intake");
    capture(app, &case["input"]).await
}

async fn conflict(app: &NativeApplication, input: &Value) -> Result<Outcome, String> {
    let before = task_head(app)?;
    let created = native(app, "task-review.create", payload(input, "review")).await?;
    let id = arg(&created, "id")?;
    let start = Instant::now();
    loop {
        let review = native(app, "task-review.get", json!({"runId":id})).await?;
        let status = review["status"].as_str().unwrap_or("unknown").to_owned();
        if !matches!(status.as_str(), "queued" | "running") {
            let paths: Vec<_> = review["evidence"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["path"].as_str())
                .collect();
            let pinned_paths: Vec<_> = input["seedRecords"]["vaultDocuments"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|v| v["path"].as_str())
                .collect();
            return Ok((
                status,
                json!({"review":review,"invariants":{"taskHeadUnchanged":before==task_head(app)?,"retrievedDocumentPaths":paths,"allPinnedSourcesRetrieved":pinned_paths.iter().all(|p|paths.contains(p))}}),
                vec![],
            ));
        }
        if start.elapsed() >= timeout() {
            let _ = native(app, "task-review.cancel", json!({"runId":id})).await;
            return Err("timeout".into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
async fn work_log(app: &NativeApplication, input: &Value, both: bool) -> Result<Outcome, String> {
    let mut request = payload(input, if both { "localization" } else { "image" });
    let attachment = images(input)?.into_iter().next().ok_or("missing asset")?;
    request["taskId"] = json!("fixture-task");
    request["expectedTaskRevision"] = json!(1);
    request["attachment"] = attachment.clone();
    let created = native(app, "task.work-log.create", request.clone()).await?;
    let id = arg(&created, "id")?;
    let image_id = created
        .pointer("/imageSummaryJob/id")
        .and_then(Value::as_str)
        .ok_or("missing image job")?;
    let translation_id = created
        .pointer("/translationJob/id")
        .and_then(Value::as_str)
        .ok_or("missing translation job")?;
    let image_job = wait_job(app, image_id).await?;
    let translation_job = if both {
        wait_job(app, translation_id).await?
    } else {
        Value::Null
    };
    let task = native(
        app,
        "task.get",
        json!({"taskId":"fixture-task","locale":request["locale"]}),
    )
    .await?;
    let mut entry = task["workLog"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == id)
        .ok_or("missing log")?
        .clone();
    let attachment_ok = entry["attachment"]["data"] == attachment["data"];
    entry["attachment"]["data"] = json!("<pinned asset>");
    let invariants = json!({"sourceTextUnchanged":entry["body"]==request["body"],"attachmentDigestMatches":attachment_ok});
    if both {
        let status =
            if image_job["status"] == "completed" && translation_job["status"] == "completed" {
                "completed"
            } else {
                "partial_or_failed"
            };
        Ok((
            status.into(),
            json!({"entry":entry,"job":translation_job,"imageJob":image_job,"invariants":invariants}),
            vec![],
        ))
    } else {
        Ok((
            terminal_status(&image_job),
            json!({"entry":entry,"job":image_job,"invariants":invariants,"background":{"translationJobId":translation_id,"drainedAfterForeground":true}}),
            vec![translation_id.into()],
        ))
    }
}
async fn history(
    app: &NativeApplication,
    input: &Value,
    seeded: &Value,
) -> Result<Outcome, String> {
    let q = native(app, "task.distillation.repair", payload(input, "history")).await?;
    let job = wait_job(app, arg(&q, "id")?).await?;
    let jid:Option<String>=database::open(&app.db_path)?.query_row("SELECT id FROM ai_jobs_v2 WHERE task_kind='task_journey_increment' AND entity_id='fixture-task' ORDER BY rowid DESC LIMIT 1",[],|r|r.get(0)).ok();
    let journey_job = if let Some(id) = jid {
        wait_job(app, &id).await?
    } else {
        Value::Null
    };
    let journey = native(
        app,
        "task.lineage",
        json!({"taskId":"fixture-task","locale":"en"}),
    )
    .await?;
    let work_log = native(
        app,
        "task.work-log.get",
        json!({"taskId":"fixture-task","locale":"en"}),
    )
    .await?;
    let events = journey["recordedJourney"]["events"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let dates: Vec<_> = events
        .iter()
        .filter_map(|e| e["occurredAt"].as_str())
        .collect();
    let recorded_chronology_valid = !dates.is_empty()
        && dates.windows(2).all(|w| w[0] <= w[1])
        && events.first().is_some_and(|e| e["type"] == "task_created");
    let actual_sources: Vec<_> = seeded["distillationInput"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| json!({"type":s["type"],"id":s["id"],"role":s["role"]}))
        .collect();
    let current_run = work_log["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|e| e["id"] == "history-log" && e["distillation"]["freshness"] == "current");
    let current_journey = journey["distillation"]["freshness"] == "current";
    let status = if job["status"] == "completed" && journey_job["status"] == "completed" {
        "completed"
    } else {
        "partial_or_failed"
    };
    Ok((
        status.into(),
        json!({"workLog":work_log,"journey":journey,"job":job,"journeyJob":journey_job,"invariants":{"recordedChronologyValid":recorded_chronology_valid,"currentRunProjection":current_run,"currentJourneyProjection":current_journey,"actualSourceIds":actual_sources,"primarySourceId":seeded["distillationInput"]["primarySource"]["id"]}}),
        vec![],
    ))
}
async fn revision(
    app: &NativeApplication,
    input: &Value,
    seeded: &Value,
) -> Result<Outcome, String> {
    let before = current_base(app)?;
    let mut request = payload(input, "revision");
    request["expectedContentHash"] = seeded["saved"]["contentHash"].clone();
    let reply = native(app, "task-knowledge.revision-send", request.clone()).await?;
    let conversation=native(app,"task-knowledge.revision-get",json!({"taskId":"fixture-task","baseRevision":request["baseRevision"],"locale":request["locale"]})).await?;
    let after = current_base(app)?;
    let state = conversation["turns"]
        .as_array()
        .and_then(|t| t.last())
        .and_then(|x| x["state"].as_str())
        .unwrap_or("unknown")
        .to_owned();
    Ok((
        state,
        json!({"reply":reply,"conversation":conversation,"invariants":{"baseRevisionUnchanged":before.0==after.0,"baseHashUnchanged":before.1==after.1,"publicationStateUnchanged":before.2==after.2}}),
        vec![],
    ))
}
/// Reuse the exact frozen V2 fixture for an offline provider-boundary
/// regression. The test's loopback server is not a real model.
pub(super) async fn history_fixture_for_contract(
    app: &NativeApplication,
) -> Result<(String, Value, Vec<String>), String> {
    let case = v2case("task_history_distillation");
    let input = &case["input"];
    let seeded = setup(app, "task_history_distillation", input)?;
    assert!(seeded.get("existingSemanticGraph").unwrap().is_null());
    history(app, input, &seeded).await
}

pub(super) async fn run(base: &str, model: &str, key: &str, selected: Option<String>) {
    let selected = selected.unwrap_or_else(|| IDS.into());
    let preflight = std::env::var("BENCH_PREFLIGHT_ONLY").as_deref() == Ok("1");
    for id in selected.split(',') {
        let case = v2case(id);
        let input = &case["input"];
        let (_root, app) = fixture(base, model, key);
        let profile = benchmark_profile(id, &app);
        let seeded = setup(&app, id, input).unwrap_or_else(|e| panic!("fixture seed {id}: {e}"));
        // No model invocation on preflight. Exercise persisted source preparation only.
        if preflight {
            if id == "capture_intake" {
                let mut request = payload(input, "capture");
                request["images"] = json!(images(input).unwrap());
                let created =
                    crate::application::task_service::TaskApplicationService::new(&app.db_path)
                        .execute("capture.create", &request)
                        .unwrap();
                assert_eq!(
                    capture_invariants(&app, arg(&created, "id").unwrap(), &request).unwrap()
                        ["attachmentDigestsMatch"],
                    true
                );
            } else if id == "task_history_distillation" {
                assert_eq!(seeded["distillationInput"]["primarySource"]["id"], "run1");
                assert!(seeded["distillationInput"]["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["id"] == "quote-check"));
            } else if id == "knowledge_revision" {
                assert_eq!(current_base(&app).unwrap().0, 2);
            } else if id == "task_conflict_review" {
                assert_eq!(task_head(&app).unwrap().0, 2);
            }
            println!(
                "PREFLIGHT {}",
                json!({"featureId":id,"caseId":case["caseId"],"status":"fixture_ready","providerCalls":0})
            );
            continue;
        }
        let start = Instant::now();
        let started = epoch();
        let result = match id {
            "capture_intake" => capture(&app, input).await,
            "task_conflict_review" => conflict(&app, input).await,
            "image_summary" => work_log(&app, input, false).await,
            "work_log_localization" => work_log(&app, input, true).await,
            "task_history_distillation" => history(&app, input, &seeded).await,
            "knowledge_revision" => revision(&app, input, &seeded).await,
            _ => panic!("unsupported v2 feature"),
        };
        let (status, output, background) =
            result.unwrap_or_else(|error| ("failed".into(), json!({"error":error}), vec![]));
        println!(
            "WORKBENCH {}",
            json!({"corpus":"feature-complex-v2","featureId":id,"caseId":case["caseId"],"sourceRef":std::env::var("BENCH_SOURCE_REF").unwrap_or_else(|_|"unknown".into()),"model":model,"profile":profile,"status":status,"startedEpochMs":started,"endedEpochMs":epoch(),"elapsedMs":start.elapsed().as_millis(),"input":input,"output":output})
        );
        for jid in background {
            let drained = wait_job(&app, &jid).await;
            println!(
                "BACKGROUND {}",
                json!({"featureId":id,"jobId":jid,"status":drained.map(|j|terminal_status(&j)).unwrap_or_else(|e|e)})
            );
        }
    }
}
