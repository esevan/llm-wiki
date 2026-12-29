//! Opt-in end-to-end feature evaluation with pinned synthetic inputs.
use super::{reports, settings, NativeApplication, NativeOperation};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

fn corpus() -> Value {
    let path = std::env::var_os("BENCH_FEATURE_CORPUS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/evals/feature-complex-v1.json")
        });
    serde_json::from_str(&std::fs::read_to_string(path).expect("pinned feature corpus"))
        .expect("valid feature corpus")
}
fn fixture(base: &str, model: &str, key: &str) -> (tempfile::TempDir, NativeApplication) {
    let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.tmp");
    std::fs::create_dir_all(&temp).unwrap();
    let root = tempfile::tempdir_in(temp).unwrap();
    let app =
        NativeApplication::isolated(&root.path().join("vault"), &root.path().join("db.sqlite3"))
            .unwrap();
    settings::save_provider(
        &app.settings_path,
        &json!({"base_url":base,"model":model,"api_key":key,
        "context_size_bytes":65536,"request_timeout_seconds":120}),
    )
    .unwrap();
    settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":"default"})).unwrap();
    (root, app)
}
fn epoch() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
async fn native(app: &NativeApplication, name: &str, input: Value) -> Result<Value, String> {
    let response = app
        .execute_workflow(NativeOperation {
            name: name.into(),
            input,
        })
        .await;
    if (200..300).contains(&response.status) {
        Ok(response.body)
    } else {
        Err(format!(
            "native_http_{}: {}",
            response.status, response.body
        ))
    }
}
pub(super) async fn notepad(app: &NativeApplication, spec: &Value) -> Result<Value, String> {
    let mut input = spec.clone();
    let id = uuid::Uuid::new_v4();
    input["operationId"] = json!(id);
    let saved = native(app, "notepad.save", input).await?;
    let reopened = native(app, "notepad.open", json!({"id":id})).await?;
    Ok(json!({"saved":saved,"note":reopened}))
}
pub(super) async fn cleanup(
    app: &NativeApplication,
    spec: &Value,
    before: Value,
) -> Result<Value, String> {
    let report_id = before["id"]
        .as_str()
        .or_else(|| before["reportId"].as_str())
        .ok_or("missing_report_id")?;
    let edits = spec["editedSections"]
        .as_array()
        .ok_or("invalid_fixture")?
        .iter()
        .map(|edit| {
            let original = spec["savedSections"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == edit["id"])
                .unwrap();
            json!({"id":edit["id"],"title":original["title"],"body":edit["markdown"],"toc":false})
        })
        .collect::<Vec<_>>();
    let preview = native(
        app,
        "report.cleanupPreview",
        json!({"reportId":report_id,"baseHash":before["fileHash"],"sections":edits}),
    )
    .await?;
    let after = native(app, "report.status", json!({"reportId":report_id})).await?;
    Ok(
        json!({"preview":preview,"originalUnchanged":before["fileHash"]==after["fileHash"]&&before["markdown"]==after["markdown"],"original":before,"after":after}),
    )
}
#[test]
fn feature_note_report_corpus_and_seed() {
    let c = corpus();
    let cases = c["features"].as_array().expect("feature list");
    let note = cases
        .iter()
        .find(|case| case["featureId"] == "notepad_organization")
        .unwrap();
    assert_eq!(note["caseId"], "feature.notepad_organization.v1");
    assert_eq!(note["input"]["organize"], true);
    let report = cases
        .iter()
        .find(|case| case["featureId"] == "report_cleanup")
        .unwrap();
    assert_eq!(report["caseId"], "feature.report_cleanup.v1");
    let (_root, app) = fixture("http://127.0.0.1:1/v1", "offline-fixture", "fixture");
    let original =
        reports::bench_seed_cleanup_report(&app, &report["input"]["savedSections"], "en").unwrap();
    assert_eq!(original["stage"], "saved");
    assert!(original["markdown"]
        .as_str()
        .unwrap()
        .contains("[Exact source](Knowledge/venue.md)"));
    assert!(original["fileHash"].as_str().is_some());
}

#[tokio::test]
#[ignore = "live loopback model only; explicit opt-in"]
async fn live_feature_note_report_benchmark() {
    let base = std::env::var("BENCH_PROVIDER_URL").expect("local provider required");
    assert!(base.starts_with("http://127.0.0.1:"));
    let model = std::env::var("BENCH_PROVIDER_MODEL").expect("explicit model required");
    let key = std::env::var("BENCH_PROVIDER_KEY").unwrap_or_else(|_| "local-benchmark".into());
    let selected = std::env::var("BENCH_WORKFLOW_CASES").ok();
    let profile = std::env::var("BENCH_FEATURE_PROFILE").unwrap_or_else(|_| "default".into());
    assert!(
        matches!(profile.as_str(), "default" | "fast" | "latency_v2" | "latency_final" | "latency_v3"),
        "unsupported note/report benchmark profile"
    );
    let c = corpus();
    for id in ["notepad_organization", "report_cleanup"] {
        if selected
            .as_ref()
            .is_some_and(|value| !value.split(',').any(|s| s == id))
        {
            continue;
        }
        let case = c["features"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["featureId"] == id)
            .unwrap();
        let input = case["input"].clone();
        let (_root, app) = fixture(&base, &model, &key);
        settings::save_agent_profile(&app.settings_path, &json!({"agentProfile":profile})).unwrap();
        // Fixture setup is outside the measured user-facing operation.
        let seeded = if id == "report_cleanup" {
            reports::bench_seed_cleanup_report(
                &app,
                &input["savedSections"],
                input["locale"].as_str().unwrap_or("en"),
            )
        } else {
            Ok(Value::Null)
        };
        let at = Instant::now();
        let started = epoch();
        let result = match id {
            "notepad_organization" => notepad(&app, &input).await,
            "report_cleanup" => match seeded {
                Ok(before) => cleanup(&app, &input, before).await,
                Err(e) => Err(format!("fixture_setup_failed: {e}")),
            },
            _ => unreachable!(),
        };
        let (status, output) = match result {
            Ok(v) if id == "report_cleanup" && v["originalUnchanged"] != true => {
                ("original_changed", v)
            }
            Ok(v) => ("completed", v),
            Err(e) => ("failed", json!({"error":e})),
        };
        println!(
            "FEATUREBENCH {}",
            json!({"corpus":c["corpusId"],"caseId":case["caseId"],"featureId":id,"workflow":id,
            "baseline":"2cd91c9","sourceRef":std::env::var("BENCH_SOURCE_REF").unwrap_or_else(|_|"1ca03d7".into()),
            "model":model,"profile":profile,"input":input,"status":status,"output":output,
            "startedEpochMs":started,"endedEpochMs":epoch(),"elapsedMs":at.elapsed().as_millis()})
        );
    }
}
