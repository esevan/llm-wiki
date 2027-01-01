use llm_wiki_plugin_sdk::{integration::*, json, plugin, Value};
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing {k}"))
}
fn on_request(call: Request) -> Result<Value, String> {
    match call {
        Request::Normalize(n) => {
            let p = n.payload;
            let e = &p["event"];
            if e["type"] != "message" || e["bot_id"].is_string() || e["subtype"].is_string() {
                return Ok(json!({"ignored":true}));
            }
            let channel = string(e, "channel")?;
            let thread = e["thread_ts"].as_str().unwrap_or(string(e, "ts")?);
            let text = string(e, "text")?;
            Ok(
                json!({"candidate":(Candidate{event_key:string(&p,"event_id")?.into(),target_key:format!("{channel}:{thread}"),target_label:format!("{channel} / {thread}"),target:json!({"channel":channel,"threadTs":thread}),text:text.into()}).into_json()}),
            )
        }
        Request::Prepare(p) => {
            if p.action != "reply_thread" {
                return Err("Unknown action".into());
            }
            let channel = string(&p.target, "channel")?;
            let thread = string(&p.target, "threadTs")?;
            let text = string(&p.input, "text")?;
            Ok(
                json!({"plan":(Plan{capability:"reply_thread".into(),method:"POST".into(),path:"/api/chat.postMessage".into(),body:json!({"channel":channel,"thread_ts":thread,"text":text,"unfurl_links":false,"unfurl_media":false})}).into_json()}),
            )
        }
        Request::Interpret(i) => {
            let receipt = match i.transport {
                Transport::Http { status: 200, body } if body["ok"] == true => {
                    match (body["channel"].as_str(), body["ts"].as_str()) {
                        (Some(c), Some(t)) if !c.is_empty() && !t.is_empty() => {
                            Receipt::Confirmed {
                                remote_id: format!("{c}:{t}"),
                            }
                        }
                        _ => Receipt::Unknown {
                            reason: "Missing message receipt".into(),
                        },
                    }
                }
                Transport::Http { status: 200, body } if body["ok"] == false => Receipt::Rejected {
                    reason: body["error"].as_str().unwrap_or("Provider rejected").into(),
                },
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
