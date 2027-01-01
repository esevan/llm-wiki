use llm_wiki_plugin_sdk::{json, plugin, Value};

fn dispatch(request: Value) -> Value {
    let p = &request["params"];
    match request["method"].as_str() {
        Some("scan") => {
            // The source ID is stable for a note. FNV-1a is not an integrity
            // hash; the host independently hashes and validates payloads.
            let note = p["settings"]["note"].as_str().unwrap_or_default();
            let hash = note.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            let identity = format!("note-{hash:016x}");
            let known = p["known"]
                .as_array()
                .is_some_and(|v| v.iter().any(|x| x == &identity));
            if known || note.is_empty() {
                json!({"items":[],"errors":[]})
            } else {
                json!({"items":[{"externalId":identity,"label":"Example note","text":note,"receipt":{"identity":identity}}],"errors":[]})
            }
        }
        Some("ack") => json!({"acknowledged":p["externalId"] == p["receipt"]["identity"]}),
        _ => json!({"error":"Unknown operation"}),
    }
}
plugin!(dispatch);
