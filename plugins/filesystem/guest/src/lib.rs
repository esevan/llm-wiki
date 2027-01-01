use base64::{engine::general_purpose::STANDARD, Engine as _};
use llm_wiki_plugin_sdk::{json, list, plugin, read, read_ref, Value};

fn error_id(s: &str) -> String {
    format!(
        "file-{:016x}",
        s.bytes()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b))
                .wrapping_mul(0x100000001b3))
    )
}
fn error(errors: &mut Vec<Value>, known: &[Value], path: &str, version: &Value, message: &str) {
    let id = error_id(&format!("{path}:{version}:{message}"));
    if errors.len() < 50 && !known.iter().any(|x| x == &format!("error:{id}")) {
        errors.push(json!({"id":id,"label":path,"message":message}));
    }
}
fn scan(params: &Value) -> Value {
    let known = params["known"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut items = Vec::new();
    let mut errors = Vec::new();
    let mut directories = vec![(String::new(), 0)];
    let mut calls = 0;
    let mut bytes = 0;
    'walk: while let Some((directory, depth)) = directories.pop() {
        if calls >= 240 {
            break;
        }
        calls += 1;
        let response = match list(&directory) {
            Ok(v) => v,
            Err(e) => {
                error(&mut errors, known, &directory, &Value::Null, &e);
                continue;
            }
        };
        for entry in response["entries"].as_array().into_iter().flatten() {
            if items.len() >= 4 || calls >= 240 {
                break 'walk;
            }
            let name = entry["name"].as_str().unwrap_or_default();
            let path = if directory.is_empty() {
                name.to_owned()
            } else {
                format!("{directory}/{name}")
            };
            if entry["directory"] == true && depth < 7 {
                directories.push((path, depth + 1));
                continue;
            }
            if entry["symlink"] == true {
                error(
                    &mut errors,
                    known,
                    &path,
                    entry,
                    "Symbolic links are not imported",
                );
                continue;
            }
            if entry["file"] != true || entry["ageMs"].as_u64().is_some_and(|age| age < 2000) {
                continue;
            }
            let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let media = match ext.as_str() {
                "png" => Some("image/png"),
                "jpeg" | "jpg" => Some("image/jpeg"),
                "gif" => Some("image/gif"),
                "webp" => Some("image/webp"),
                _ => None,
            };
            if media.is_none()
                && !matches!(
                    ext.as_str(),
                    "txt" | "md" | "markdown" | "csv" | "json" | "log" | "tsv" | "yaml" | "yml"
                )
            {
                error(
                    &mut errors,
                    known,
                    &path,
                    &entry["bytes"],
                    "Unsupported file type; left in drop folder",
                );
                continue;
            }
            let max = if media.is_some() {
                2 * 1024 * 1024
            } else {
                20_000
            };
            let size = entry["bytes"].as_u64().unwrap_or(0) as usize;
            if size > max {
                error(
                    &mut errors,
                    known,
                    &path,
                    &entry["bytes"],
                    "File size limit exceeded",
                );
                continue;
            }
            if bytes + size * 4 / 3 > 3 * 1024 * 1024 {
                break 'walk;
            }
            calls += 1;
            let response = match if media.is_some() {
                read_ref(&path, max)
            } else {
                read(&path, max)
            } {
                Ok(v) => v,
                Err(e) => {
                    error(&mut errors, known, &path, &entry["bytes"], &e);
                    continue;
                }
            };
            let id = &response["externalId"];
            if known.contains(id) {
                continue;
            }
            let data = response["data"].as_str().unwrap_or_default();
            let mut item = json!({"externalId":id,"label":path,"text":"","receipt":null});
            if let Some(media) = media {
                item["image"] = json!({"name":name,"mediaType":media,"sourceId":id});
            } else {
                let text = STANDARD
                    .decode(data)
                    .ok()
                    .and_then(|v| String::from_utf8(v).ok());
                match text {
                    Some(text) if !text.contains('\0') && !text.trim().is_empty() => {
                        item["text"] = json!(text)
                    }
                    _ => {
                        error(
                            &mut errors,
                            known,
                            &path,
                            &entry["bytes"],
                            "Only non-empty UTF-8 text is supported",
                        );
                        continue;
                    }
                }
            }
            bytes += size * 4 / 3;
            items.push(item);
        }
    }
    json!({"items":items,"errors":errors})
}
fn dispatch(request: Value) -> Value {
    match request["method"].as_str() {
        Some("scan") => scan(&request["params"]),
        Some("ack") => json!({"acknowledged":true,"disposition":"archive"}),
        _ => json!({"error":"Unknown operation"}),
    }
}
plugin!(dispatch);
