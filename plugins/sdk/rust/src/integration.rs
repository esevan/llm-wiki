//! Provider-neutral integration ABI. Provider data remains plugin-owned JSON.
use crate::{json, Value};

#[derive(Debug)]
pub enum Request {
    Normalize(Normalize),
    Prepare(Prepare),
    Interpret(Interpret),
}
#[derive(Debug)]
pub struct Normalize {
    pub payload: Value,
}
#[derive(Debug)]
pub struct Prepare {
    pub action: String,
    pub target: Value,
    pub input: Value,
}
#[derive(Debug)]
pub struct Interpret {
    pub action: String,
    pub transport: Transport,
}
#[derive(Debug)]
pub enum Transport {
    Http { status: u16, body: Value },
    NotSent { reason: String },
    Unknown { reason: String },
}
#[derive(Debug)]
pub struct Candidate {
    /// Event identity differs from stable conversation/issue identity.
    pub event_key: String,
    pub target_key: String,
    pub target_label: String,
    pub target: Value,
    pub text: String,
}
impl Candidate {
    pub fn into_json(self) -> Value {
        json!({"eventKey":self.event_key,"targetKey":self.target_key,"targetLabel":self.target_label,"target":self.target,"text":self.text})
    }
}
#[derive(Debug)]
pub struct Plan {
    /// Manifest-declared capability name, not a URL, account or credential.
    pub capability: String,
    pub method: String,
    pub path: String,
    pub body: Value,
}
impl Plan {
    pub fn into_json(self) -> Value {
        json!({"capability":self.capability,"method":self.method,"path":self.path,"body":self.body})
    }
}
#[derive(Debug)]
pub enum Receipt {
    Confirmed { remote_id: String },
    Accepted,
    Rejected { reason: String },
    Unknown { reason: String },
}
impl Receipt {
    pub fn into_json(self) -> Value {
        match self {
            Self::Confirmed { remote_id } => json!({"state":"confirmed","remoteId":remote_id}),
            Self::Accepted => json!({"state":"accepted"}),
            Self::Rejected { reason } => json!({"state":"rejected","reason":reason}),
            Self::Unknown { reason } => json!({"state":"unknown","reason":reason}),
        }
    }
}
fn fields(v: &Value, expected: &[&str]) -> Result<(), String> {
    let o = v.as_object().ok_or("Expected object")?;
    if o.len() != expected.len() || !expected.iter().all(|k| o.contains_key(*k)) {
        return Err("Unexpected or missing fields".into());
    }
    Ok(())
}
fn string(v: &Value, k: &str) -> Result<String, String> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("Invalid {k}"))
}
fn parse(v: Value) -> Result<Request, String> {
    fields(&v, &["version", "method", "params"])?;
    if v["version"] != 2 {
        return Err("Expected integration protocol version 2".into());
    }
    let p = &v["params"];
    match v["method"].as_str() {
        Some("normalize") => {
            fields(p, &["payload"])?;
            Ok(Request::Normalize(Normalize {
                payload: p["payload"].clone(),
            }))
        }
        Some("prepare") => {
            fields(p, &["action", "target", "input"])?;
            Ok(Request::Prepare(Prepare {
                action: string(p, "action")?,
                target: p["target"].clone(),
                input: p["input"].clone(),
            }))
        }
        Some("interpret") => {
            fields(p, &["action", "transport"])?;
            let t = &p["transport"];
            let transport = match t["kind"].as_str() {
                Some("http") => {
                    fields(t, &["kind", "status", "body"])?;
                    let status = t["status"]
                        .as_u64()
                        .filter(|s| (100..600).contains(s))
                        .ok_or("Invalid HTTP status")? as u16;
                    Transport::Http {
                        status,
                        body: t["body"].clone(),
                    }
                }
                Some("not_sent") => {
                    fields(t, &["kind", "reason"])?;
                    Transport::NotSent {
                        reason: string(t, "reason")?,
                    }
                }
                Some("unknown") => {
                    fields(t, &["kind", "reason"])?;
                    Transport::Unknown {
                        reason: string(t, "reason")?,
                    }
                }
                _ => return Err("Unknown transport outcome".into()),
            };
            Ok(Request::Interpret(Interpret {
                action: string(p, "action")?,
                transport,
            }))
        }
        _ => Err("Unknown integration method".into()),
    }
}
pub fn error(message: impl Into<String>) -> Value {
    json!({"error":message.into()})
}
/// Dispatch v2 through the existing isolated WASM ABI. No ambient network.
pub fn dispatch(request: Value, handler: impl FnOnce(Request) -> Result<Value, String>) -> Value {
    parse(request).and_then(handler).unwrap_or_else(error)
}
