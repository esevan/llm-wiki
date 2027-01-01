use llm_wiki_plugin_sdk::{integration::*, json, plugin, Value};
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing {k}"))
}
fn segment(s: &str) -> Result<&str, String> {
    if !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Ok(s)
    } else {
        Err("Invalid issue identity".into())
    }
}
// Jira-specific ADF and change details never enter the host.
fn document_text(v: &Value, out: &mut String, depth: usize) {
    if depth > 32 || out.len() > 16_000 {
        return;
    }
    if let Some(s) = v.as_str() {
        out.push_str(s);
        return;
    }
    if v["type"] == "text" {
        if let Some(t) = v["text"].as_str() {
            out.push_str(t);
        }
    }
    if let Some(children) = v["content"].as_array() {
        for child in children {
            document_text(child, out, depth + 1);
        }
    }
    if matches!(
        v["type"].as_str(),
        Some("paragraph" | "heading" | "hardBreak")
    ) {
        out.push('\n');
    }
}
fn normalize(p: Value) -> Result<Value, String> {
    let kind = match p["webhookEvent"].as_str() {
        Some(
            k @ ("jira:issue_created" | "jira:issue_updated" | "comment_created"
            | "comment_updated"),
        ) => k,
        _ => return Ok(json!({"ignored":true})),
    };
    let issue_id = segment(string(&p["issue"], "id")?)?;
    let key = segment(string(&p["issue"], "key")?)?;
    // A transport-provided immutable delivery key is preferred. Webhook
    // entity changes otherwise derive a key from the provider's stable IDs.
    let event_key = if let Some(event) = p["event_id"].as_str().filter(|s| !s.is_empty()) {
        event.to_owned()
    } else {
        let revision = if kind == "jira:issue_created" {
            "created".to_owned()
        } else if kind == "jira:issue_updated" {
            p["changelog"]["id"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| p["timestamp"].as_u64().map(|t| t.to_string()))
                .ok_or("Missing update revision")?
        } else {
            let id = string(&p["comment"], "id")?;
            if kind == "comment_created" {
                id.to_owned()
            } else {
                format!("{id}:{}", string(&p["comment"], "updated")?)
            }
        };
        format!("{issue_id}:{kind}:{revision}")
    };
    let mut text = String::new();
    if kind.starts_with("comment_") {
        let body = p["comment"].get("body").unwrap_or(&p["comment"]["text"]);
        document_text(body, &mut text, 0);
    } else {
        text.push_str(string(&p["issue"]["fields"], "summary")?);
        if !p["issue"]["fields"]["description"].is_null() {
            text.push('\n');
            document_text(&p["issue"]["fields"]["description"], &mut text, 0);
        }
        if let Some(items) = p["changelog"]["items"].as_array() {
            for item in items.iter().take(50) {
                if let Some(field) = item["field"].as_str() {
                    text.push_str(&format!(
                        "\n{field}: {} → {}",
                        item["fromString"].as_str().unwrap_or(""),
                        item["toString"].as_str().unwrap_or("")
                    ));
                }
            }
        }
    }
    let text: String = text.chars().take(20_000).collect();
    if text.trim().is_empty() {
        return Err("No readable issue content".into());
    }
    Ok(
        json!({"candidate":Candidate{event_key,target_key:issue_id.into(),target_label:key.into(),target:json!({"issueId":issue_id,"issueKey":key}),text}.into_json()}),
    )
}
// ADF represents line breaks as separate paragraphs, not provider-specific
// logic in the generic Host.
fn adf_comment(text: &str) -> Value {
    let paragraphs: Vec<Value> = text
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                json!({"type":"paragraph","content":[]})
            } else {
                json!({"type":"paragraph","content":[{"type":"text","text":line}]})
            }
        })
        .collect();
    json!({"body":{"type":"doc","version":1,"content":paragraphs}})
}
fn on_request(call: Request) -> Result<Value, String> {
    match call {
        Request::Normalize(n) => normalize(n.payload),
        Request::Prepare(p) => {
            let issue = segment(string(&p.target, "issueId")?)?;
            let (path, body) = match p.action.as_str() {
                "add_comment" => (
                    format!("/rest/api/3/issue/{issue}/comment"),
                    adf_comment(string(&p.input, "comment")?),
                ),
                "transition" => (
                    format!("/rest/api/3/issue/{issue}/transitions"),
                    json!({"transition":{"id":segment(string(&p.input,"transitionId")?)?}}),
                ),
                _ => return Err("Unknown action".into()),
            };
            Ok(
                json!({"plan":(Plan {capability:p.action,method:"POST".into(),path,body}).into_json()}),
            )
        }
        Request::Interpret(i) => {
            let receipt = match i.transport {
                Transport::Http { status: 201, body } if i.action == "add_comment" => {
                    match body["id"].as_str() {
                        Some(id) if !id.is_empty() => Receipt::Confirmed {
                            remote_id: id.into(),
                        },
                        _ => Receipt::Unknown {
                            reason: "Comment ID missing".into(),
                        },
                    }
                }
                Transport::Http { status: 204, .. } if i.action == "transition" => {
                    Receipt::Accepted
                }
                Transport::Http { status, .. } if (400..500).contains(&status) => {
                    Receipt::Rejected {
                        reason: format!("Provider HTTP {status}"),
                    }
                }
                Transport::NotSent { reason } => Receipt::Rejected { reason },
                Transport::Unknown { reason } => Receipt::Unknown { reason },
                _ => Receipt::Unknown {
                    reason: "Unexpected provider response".into(),
                },
            };
            Ok(json!({"receipt":receipt.into_json()}))
        }
    }
}
fn dispatch_call(request: Value) -> Value {
    dispatch(request, on_request)
}
plugin!(dispatch_call);
