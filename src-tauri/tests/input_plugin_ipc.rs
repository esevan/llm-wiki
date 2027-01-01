use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn ipc(method: &str, params: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_llm-wiki-desktop"))
        .arg("--input-plugin-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["jsonrpc"], "2.0");
    reply
}
#[test]
fn packaged_process_scans_and_acknowledges_after_explicit_host_receipt() {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".tmp");
    fs::create_dir_all(&parent).unwrap();
    let dir = tempfile::tempdir_in(parent).unwrap();
    let source = dir.path().join("decision.md");
    fs::write(&source, "# Finish draft").unwrap();
    fs::write(dir.path().join("invalid.exe"), "unsupported").unwrap();
    let img = dir.path().join("screenshot.png");
    fs::write(
        &img,
        include_bytes!("../../tests/evals/feature-room-quote-v1.png"),
    )
    .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2250));
    let settings = json!({"directory":dir.path()});
    let r = ipc("scan", json!({"version":1,"settings":settings,"known":[]}));
    let item = &r["result"]["items"][0];
    assert_eq!(item["text"], "# Finish draft");
    assert!(source.is_file());
    assert_eq!(r["result"]["errors"][0]["label"], "invalid.exe");
    let image = &r["result"]["items"][1];
    assert_eq!(image["label"], "screenshot.png");
    assert_eq!(image["image"]["mediaType"], "image/png");
    assert!(img.is_file());
    let known = [item["externalId"].clone(), image["externalId"].clone()];
    assert_eq!(
        ipc(
            "scan",
            json!({"version":1,"settings":settings,"known":known})
        )["result"]["items"],
        json!([])
    );
    let ack = json!({"version":1,"settings":settings,"externalId":item["externalId"],"receipt":item["receipt"]});
    assert_eq!(ipc("ack", ack.clone())["result"]["acknowledged"], true);
    assert!(!source.exists());
    assert_eq!(ipc("ack", ack)["result"]["acknowledged"], true);
    let image_ack = json!({"version":1,"settings":settings,"externalId":image["externalId"],"receipt":image["receipt"]});
    assert_eq!(ipc("ack", image_ack)["result"]["acknowledged"], true);
    assert!(!img.exists());
    assert!(dir.path().join("invalid.exe").exists());
}

#[test]
fn portable_guest_runs_in_app_worker_and_cannot_ack_before_receipt() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let module = STANDARD.encode(include_bytes!(
        "../../plugins/examples/static-note/plugin.wasm"
    ));
    let input = json!({"version":1,"method":"scan","params":{"version":1,"settings":{"note":"Review the interface"},"known":[]}});
    let result = ipc(
        "execute",
        json!({"version":1,"module":module,"request":input}),
    );
    let item = &result["result"]["items"][0];
    assert_eq!(item["text"], "Review the interface");
    let input = json!({"version":1,"method":"ack","params":{"externalId":"unrelated","receipt":item["receipt"]}});
    assert_eq!(
        ipc(
            "execute",
            json!({"version":1,"module":module,"request":input})
        )["result"]["acknowledged"],
        false
    );
}
#[test]
fn real_filesystem_guest_requests_archive_and_worker_scope_is_enforced() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let parent = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".tmp");
    fs::create_dir_all(&parent).unwrap();
    let dir = tempfile::tempdir_in(parent).unwrap();
    fs::write(dir.path().join("note.md"), "Review this evidence").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let module = STANDARD.encode(include_bytes!("../../plugins/filesystem/plugin.wasm"));
    let request = json!({"version":1,"method":"scan","params":{"settings":{},"known":[]}});
    let result = ipc(
        "execute",
        json!({"version":1,"module":module,"request":request,"directory":dir.path()}),
    );
    let item = &result["result"]["items"][0];
    assert_eq!(item["text"], "Review this evidence");
    assert_eq!(item["receipt"]["relativePath"], "note.md");
    let receipt = json!({"version":1,"method":"ack","params":{"externalId":item["externalId"],"receipt":item["receipt"]}});
    let result = ipc(
        "execute",
        json!({"version":1,"module":module,"request":receipt}),
    );
    assert_eq!(result["result"]["disposition"], "archive");
    // The guest did not delete anything. Only the host's durable-Capture ACK path can do that.
    assert!(dir.path().join("note.md").exists());
    let no_permission = ipc(
        "execute",
        json!({"version":1,"module":module,"request":request}),
    );
    assert!(no_permission["result"]["items"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(no_permission["result"]["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("not granted"));
}
