use super::{
    document_filename, task_assistance, vault, vault_navigation, NativeApplication, NativeResponse,
};
use crate::{
    adapters::vault::{create_file_atomically, MarkdownVaultAdapter},
    ports::vault_repository::VaultRepository,
    workflow_foundation::PromptId,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

const MAX_NOTE: usize = 65_536;
const MAX_TOTAL_IMAGES: usize = 20 * 1024 * 1024;
const MAX_IMAGES: usize = 8;
const MAX_MEMO_FILE: u64 = 128 * 1024;
const MEMO_LIMIT: usize = 30;
static EDIT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NoteInput {
    operation_id: uuid::Uuid,
    text: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    attachments: Vec<Attachment>,
    #[serde(default)]
    organize: bool,
    #[serde(default)]
    locale: String,
    #[serde(default)]
    edit: Option<EditInput>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EditInput {
    id: uuid::Uuid,
    expected_hash: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Attachment {
    id: u32,
    name: String,
    media_type: String,
    data: String,
}

struct Asset {
    bytes: Vec<u8>,
    path: String,
}

fn note_directory(root: &Path, with_images: bool) -> Result<PathBuf, ()> {
    let root = root.canonicalize().map_err(|_| ())?;
    let mut directory = root.clone();
    for component in ["Knowledge", "Notes"]
        .into_iter()
        .chain(with_images.then_some("assets"))
    {
        directory.push(component);
        match std::fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(()),
        }
        if !std::fs::symlink_metadata(&directory)
            .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
            || !directory.canonicalize().is_ok_and(|path| path == directory)
        {
            return Err(());
        }
    }
    Ok(root)
}

fn note_title(note: &str) -> String {
    for candidate in note.lines() {
        let line = candidate.trim();
        let line = line
            .trim_start_matches(['#', '>', '-', '+', '*'])
            .trim_start();
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let line = if digits > 0
            && (line[digits..].starts_with(". ") || line[digits..].starts_with(") "))
        {
            &line[digits + 2..]
        } else {
            line
        };
        let normalized = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.is_empty() {
            continue;
        }
        let end = normalized
            .char_indices()
            .find_map(|(i, c)| {
                let next = i + c.len_utf8();
                (matches!(c, '。' | '！' | '？')
                    || (matches!(c, '.' | '!' | '?') && normalized[next..].starts_with(' ')))
                .then_some(next)
            })
            .unwrap_or(normalized.len());
        let sentence = &normalized[..end];
        if sentence.chars().count() > 90 {
            return format!(
                "{}…",
                sentence.chars().take(89).collect::<String>().trim_end()
            );
        }
        return sentence.to_owned();
    }
    "Note".into()
}

fn marker(id: u32) -> String {
    format!("[[screenshot:{id}]]")
}

fn assets(input: &NoteInput) -> Result<BTreeMap<u32, Asset>, ()> {
    if input.attachments.len() > MAX_IMAGES {
        return Err(());
    }
    let mut total = 0;
    let mut assets = BTreeMap::new();
    for attachment in &input.attachments {
        let id = attachment.id;
        let limit = vault_navigation::IMAGE_LIMIT as usize;
        if id == 0
            || assets.contains_key(&id)
            || input.text.matches(&marker(id)).count() != 1
            || attachment.name.len() > 1024
            || attachment.data.len() > limit.div_ceil(3) * 4
        {
            return Err(());
        }
        let bytes = STANDARD.decode(&attachment.data).map_err(|_| ())?;
        total += bytes.len();
        if bytes.len() > limit
            || total > MAX_TOTAL_IMAGES
            || vault_navigation::raster_media_type(&bytes) != Some(attachment.media_type.as_str())
        {
            return Err(());
        }
        let extension = match attachment.media_type.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => return Err(()),
        };
        let path = format!("assets/{:x}.{extension}", Sha256::digest(&bytes));
        assets.insert(id, Asset { bytes, path });
    }
    Ok(assets)
}

fn write_asset(notes: &Path, asset: &Asset) -> Result<(), ()> {
    let target = notes.join(&asset.path);
    match create_file_atomically(&target, &asset.bytes) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if std::fs::symlink_metadata(&target).is_ok_and(|m| m.file_type().is_file())
                && vault_navigation::bounded_read(&target, vault_navigation::IMAGE_LIMIT)
                    .is_ok_and(|bytes| bytes == asset.bytes)
            {
                Ok(())
            } else {
                Err(())
            }
        }
        Err(_) => Err(()),
    }
}

fn plain_markdown(text: &str) -> String {
    text.lines()
        .map(|line| {
            line.trim().chars().fold(String::new(), |mut out, c| {
                if matches!(
                    c,
                    '\\' | '`'
                        | '*'
                        | '_'
                        | '['
                        | ']'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '#'
                        | '!'
                        | '+'
                        | '-'
                        | '.'
                        | '|'
                        | '~'
                        | '&'
                ) {
                    out.push('\\');
                }
                out.push(c);
                out
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn embed(asset: &Asset, alt: &str) -> String {
    format!(
        "![{}]({})",
        plain_markdown(&alt.split_whitespace().collect::<Vec<_>>().join(" ")),
        asset.path
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Organized {
    title: String,
    blocks: Vec<Block>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    heading: String,
    text: String,
    images: Vec<Placement>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    id: u32,
    alt: String,
}

fn organized_markdown(
    result: Value,
    assets: &BTreeMap<u32, Asset>,
) -> Result<(String, String), ()> {
    let result: Organized = serde_json::from_value(result).map_err(|_| ())?;
    let title: String = result
        .title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(90)
        .collect();
    if title.is_empty()
        || title.contains('\0')
        || result.blocks.is_empty()
        || result.blocks.len() > 64
    {
        return Err(());
    }
    let mut seen = BTreeSet::new();
    let mut body = Vec::new();
    for block in result.blocks {
        if [&block.heading, &block.text]
            .iter()
            .any(|text| text.contains('\0') || text.contains("[[screenshot:"))
        {
            return Err(());
        }
        let heading = block
            .heading
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !heading.is_empty() {
            body.push(format!("## {}", plain_markdown(&heading)));
        }
        if !block.text.trim().is_empty() {
            body.push(plain_markdown(block.text.trim()));
        }
        for image in block.images {
            if !seen.insert(image.id) || image.alt.contains('\0') {
                return Err(());
            }
            let asset = assets.get(&image.id).ok_or(())?;
            let alt: String = image.alt.chars().take(160).collect();
            body.push(embed(
                asset,
                if alt.trim().is_empty() {
                    "Screenshot"
                } else {
                    &alt
                },
            ));
        }
    }
    let body = body.join("\n\n");
    if seen.len() != assets.len() || body.trim().is_empty() || body.len() > MAX_NOTE {
        return Err(());
    }
    Ok((title, body))
}

fn failure(status: u16, detail: &str) -> NativeResponse {
    NativeResponse {
        status,
        body: json!({"detail":detail}),
    }
}

fn memo_path(path: &Path) -> Option<String> {
    Some(format!("Knowledge/Notes/{}", path.file_name()?.to_str()?))
}

fn memo_header(raw: &str) -> Option<(&str, &str, &str)> {
    let (rest, newline) = raw
        .strip_prefix("---\n")
        .map(|r| (r, "\n"))
        .or_else(|| raw.strip_prefix("---\r\n").map(|r| (r, "\r\n")))?;
    let (header, body) = rest.split_once(&format!("{newline}---{newline}"))?;
    Some((header, body, newline))
}

fn memo_id(path: &Path, metadata: &serde_yaml::Mapping) -> Option<uuid::Uuid> {
    if let Some(id) = metadata.get("llm_wiki_memo_id") {
        return id.as_str()?.parse().ok();
    }
    let stem = path.file_stem()?.to_str()?;
    let id: uuid::Uuid = stem.parse().ok()?;
    (stem == id.to_string()).then_some(id)
}

fn read_memo(path: &Path) -> Result<String, ()> {
    if !std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
        || path.canonicalize().map_err(|_| ())? != path
    {
        return Err(());
    }
    String::from_utf8(vault_navigation::bounded_read(path, MAX_MEMO_FILE).map_err(|_| ())?)
        .map_err(|_| ())
}

fn memo_entries(dir: &Path) -> Result<impl Iterator<Item = std::fs::DirEntry>, ()> {
    if dir.canonicalize().map_err(|_| ())? != dir {
        return Err(());
    }
    Ok(std::fs::read_dir(dir)
        .map_err(|_| ())?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "md")
                && entry.file_type().is_ok_and(|kind| kind.is_file())
        }))
}

fn read_memo_metadata(path: &Path) -> Option<serde_yaml::Mapping> {
    // Only read frontmatter while looking up a memo, not every memo body.
    if !path
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && !meta.file_type().is_symlink())
        || path.canonicalize().ok().as_deref() != Some(path)
    {
        return None;
    }
    let mut reader = BufReader::new(std::fs::File::open(path).ok()?.take(MAX_MEMO_FILE));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    if line.trim_end_matches(['\r', '\n']) != "---" {
        return None;
    }
    let mut header = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line.trim_end_matches(['\r', '\n']) == "---" {
            break;
        }
        header.push_str(&line);
    }
    serde_yaml::from_str(&header).ok()
}

fn read_memo_id(path: &Path) -> Option<uuid::Uuid> {
    memo_id(path, &read_memo_metadata(path)?)
}

const CREATED_KEY: &str = "llm_wiki_memo_created_at";

fn memo_creation(
    path: &Path,
    metadata: &serde_yaml::Mapping,
) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    metadata
        .get(CREATED_KEY)
        .and_then(serde_yaml::Value::as_str)
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
        .or_else(|| {
            let file = std::fs::symlink_metadata(path).ok()?;
            let time = file.created().or_else(|_| file.modified()).ok()?;
            Some(chrono::DateTime::<chrono::Local>::from(time).fixed_offset())
        })
}

// Never grant the editor a general Vault file-write capability.
fn memo_file(root: &Path, id: uuid::Uuid) -> Result<Option<(PathBuf, String)>, ()> {
    let root = root.canonicalize().map_err(|_| ())?;
    let mut paths = memo_entries(&root.join("Knowledge/Notes"))?
        .map(|entry| entry.path())
        .filter(|path| read_memo_id(path) == Some(id));
    let Some(path) = paths.next() else {
        return Ok(None);
    };
    if paths.next().is_some() {
        return Err(());
    }
    let raw = read_memo(&path)?;
    let (_, _, metadata) = memo_parts(&raw).ok_or(())?;
    if memo_id(&path, &metadata) != Some(id) {
        return Err(());
    }
    Ok(Some((path, raw)))
}

fn memo_parts(raw: &str) -> Option<(&str, &str, serde_yaml::Mapping)> {
    let (header, body, newline) = memo_header(raw)?;
    let metadata: serde_yaml::Mapping = serde_yaml::from_str(header).ok()?;
    if metadata.get("title")?.as_str()?.trim().is_empty()
        || metadata
            .get("llm_wiki_managed")
            .and_then(serde_yaml::Value::as_bool)
            == Some(true)
        || crate::domain::report::private_report("Knowledge/Notes", raw)
    {
        return None;
    }
    let body = body.strip_prefix(newline).unwrap_or(body);
    Some((&raw[..raw.len() - body.len()], body, metadata))
}

pub(super) fn list(app: &NativeApplication, input: &Value) -> NativeResponse {
    let query = input["query"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(200)
        .collect::<String>()
        .to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let Ok(root) = app.vault.canonicalize() else {
        return failure(404, "vault_unavailable");
    };
    let cursor = input["cursor"].as_str().filter(|value| !value.is_empty());
    if cursor.is_some_and(|value| value.len() > 100 || !value.is_ascii()) {
        return failure(400, "invalid_note_cursor");
    }
    let directory = root.join("Knowledge/Notes");
    if !directory.exists() {
        return NativeResponse {
            status: 200,
            body: json!({"notes":[],"nextCursor":null}),
        };
    }
    let Ok(entries) = memo_entries(&directory) else {
        return failure(404, "notes_unavailable");
    };
    let mut counts = BTreeMap::new();
    let mut entries: Vec<_> = entries
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = read_memo_metadata(&path)?;
            let id = memo_id(&path, &metadata)?;
            *counts.entry(id).or_insert(0usize) += 1;
            let created = memo_creation(&path, &metadata);
            // Keep the original local calendar day from dated filenames, including synced copies.
            let date = path
                .file_stem()
                .and_then(|stem| stem.to_str()?.split_once(' '))
                .filter(|(prefix, _)| {
                    prefix.len() == 6 && prefix.bytes().all(|b| b.is_ascii_digit())
                })
                .and_then(|(prefix, _)| chrono::NaiveDate::parse_from_str(prefix, "%y%m%d").ok())
                .or_else(|| created.map(|value| value.date_naive()));
            let instant = created
                .map(|value| {
                    value
                        .with_timezone(&chrono::Utc)
                        .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
                })
                .unwrap_or_default();
            let day = date.map(|value| value.to_string());
            let key = format!("{}|{instant}|{id}", day.as_deref().unwrap_or("0000-00-00"));
            Some((key, path, id, day))
        })
        .collect();
    entries.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let mut page = entries
        .into_iter()
        .filter(|(key, _, _, _)| cursor.is_none_or(|after| key.as_str() < after))
        .filter_map(|(key, path, id, day)| {
            if counts.get(&id) != Some(&1) {
                return None;
            }
            let raw = read_memo(&path).ok()?;
            let (_, body, metadata) = memo_parts(&raw)?;
            if memo_id(&path, &metadata) != Some(id) {
                return None;
            }
            let title = vault::document_title(&path, &raw);
            if !terms.is_empty() {
                let searchable = format!("{title}\n{body}").to_lowercase();
                if !terms.iter().all(|term| searchable.contains(term)) {
                    return None;
                }
            }
            Some((key, json!({"id":id,"title":title,"createdDate":day})))
        })
        .take(MEMO_LIMIT + 1)
        .collect::<Vec<_>>();
    let next_cursor = if page.len() > MEMO_LIMIT {
        page.pop();
        page.last().map(|(key, _)| key.clone())
    } else {
        None
    };
    let notes: Vec<_> = page.into_iter().map(|(_, note)| note).collect();
    NativeResponse {
        status: 200,
        body: json!({"notes":notes,"nextCursor":next_cursor}),
    }
}

pub(super) fn open(app: &NativeApplication, input: &Value) -> NativeResponse {
    if let Some((id, (path, raw))) = input["id"]
        .as_str()
        .and_then(|id| id.parse::<uuid::Uuid>().ok())
        .and_then(|id| {
            memo_file(&app.vault, id)
                .ok()
                .flatten()
                .map(|file| (id, file))
        })
    {
        if let Some((_, body, _)) = memo_parts(&raw) {
            return NativeResponse {
                status: 200,
                body: json!({
                    "id":id,"title":vault::document_title(&path,&raw),"text":body,"hash":digest(raw.as_bytes())
                }),
            };
        }
    }
    failure(404, "memo_not_found")
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn edit_conflict(current: Option<&str>) -> NativeResponse {
    NativeResponse {
        status: 409,
        body: json!({"detail":"note_changed","currentHash":current.filter(|raw| memo_parts(raw).is_some()).map(|raw| digest(raw.as_bytes()))}),
    }
}

fn save_edit(
    app: &NativeApplication,
    edit: &EditInput,
    body: &str,
    assets: &BTreeMap<u32, Asset>,
) -> NativeResponse {
    let title = edit.title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.contains(['\0', '\r', '\n']) {
        return failure(400, "invalid_note_title");
    }
    let Ok(_guard) = EDIT_LOCK.lock() else {
        return failure(409, "note_save_failed");
    };
    let Ok(Some((path, original))) = memo_file(&app.vault, edit.id) else {
        return edit_conflict(None);
    };
    let Some(relative) = memo_path(&path) else {
        return edit_conflict(None);
    };
    let Some((header, previous_body, mut metadata)) = memo_parts(&original) else {
        return edit_conflict(None);
    };
    let same_title = metadata.get("title").and_then(serde_yaml::Value::as_str) == Some(title);
    let original_creation = (previous_body != body || !same_title)
        .then(|| memo_creation(&path, &metadata))
        .flatten()
        .filter(|_| !metadata.contains_key(CREATED_KEY));
    if let Some(created) = original_creation {
        metadata.insert(CREATED_KEY.into(), created.to_rfc3339().into());
    }
    let markdown = if same_title && original_creation.is_none() {
        format!("{header}{body}")
    } else {
        metadata.insert("title".into(), title.into());
        let Ok(frontmatter) = serde_yaml::to_string(&metadata) else {
            return failure(400, "invalid_note_title");
        };
        format!("---\n{frontmatter}---\n\n{body}")
    };
    if markdown.len() as u64 > MAX_MEMO_FILE {
        return failure(400, "invalid_note");
    }
    if original != markdown {
        if digest(original.as_bytes()) != edit.expected_hash {
            return edit_conflict(Some(&original));
        }
        if !assets.is_empty() {
            let Ok(root) = note_directory(&app.vault, true) else {
                return failure(409, "note_save_failed");
            };
            for asset in assets.values() {
                if write_asset(&root.join("Knowledge/Notes"), asset).is_err() {
                    return failure(409, "note_save_failed");
                }
            }
        }
        // Recheck after attachment I/O so a changed or moved original is not overwritten.
        match memo_file(&app.vault, edit.id) {
            Ok(Some((current, raw))) if current == path && raw == original => (),
            Ok(Some((_, raw))) => return edit_conflict(Some(&raw)),
            _ => return edit_conflict(None),
        }
        if vault::atomic_write(&app.vault, &relative, &markdown).is_err() {
            return failure(409, "note_save_failed");
        }
    }
    NativeResponse {
        status: 200,
        body: json!({"title":title,"path":relative,"text":body,"hash":digest(markdown.as_bytes())}),
    }
}

pub(super) async fn save(app: &NativeApplication, input: Value) -> NativeResponse {
    // Apply a byte ceiling before cloning/deserializing incoming images.
    if input["attachments"].as_array().is_some_and(|images| {
        images.len() > MAX_IMAGES
            || images
                .iter()
                .map(|image| image["data"].as_str().map_or(0, str::len))
                .sum::<usize>()
                > MAX_TOTAL_IMAGES.div_ceil(3) * 4 + MAX_IMAGES * 4
    }) {
        return failure(400, "invalid_note_images");
    }
    let Ok(input) = serde_json::from_value::<NoteInput>(input) else {
        return failure(400, "invalid_note");
    };
    let note = input.text.as_str();
    if note.trim().is_empty()
        || note.len() > MAX_NOTE
        || note.contains('\0')
        || (input.edit.is_some() && input.organize)
    {
        return failure(400, "invalid_note");
    }
    let requested_title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty());
    if requested_title.is_some_and(|title| {
        input.edit.is_some() || title.chars().count() > 120 || title.contains(['\0', '\r', '\n'])
    }) {
        return failure(400, "invalid_note_title");
    }
    let Ok(assets) = assets(&input) else {
        return failure(400, "invalid_note_images");
    };
    let (title, body) = if input.organize {
        let mut ordered: Vec<_> = input.attachments.iter().collect();
        ordered.sort_by_key(|image| note.find(&marker(image.id)));
        let context = json!({
            "note":note,"locale":if input.locale.starts_with("ko") {"ko"} else {"en"},
            "attachments":ordered.iter().map(|image| json!({
                "id":image.id,"name":image.name,"mediaType":image.media_type,"data":image.data
            })).collect::<Vec<_>>()
        });
        let (context, images) = task_assistance::image_context(&context);
        let response = task_assistance::provider_json_with_images(
            &app.settings_path,
            "knowledge_draft",
            PromptId::NotepadOrganization,
            context,
            &images,
            None,
        )
        .await;
        match response
            .ok()
            .and_then(|value| organized_markdown(value, &assets).ok())
        {
            Some(content) => content,
            None => return failure(422, "note_organization_failed"),
        }
    } else {
        let mut title_source = note.to_owned();
        let mut body = note.to_owned();
        for (id, asset) in &assets {
            title_source = title_source.replace(&marker(*id), "");
            let alt = if input.locale.starts_with("ko") {
                format!("스크린샷 {id}")
            } else {
                format!("Screenshot {id}")
            };
            body = body.replace(&marker(*id), &embed(asset, &alt));
        }
        (note_title(&title_source), body)
    };
    if let Some(edit) = &input.edit {
        return save_edit(app, edit, &body, &assets);
    }
    let title = requested_title.unwrap_or(&title);
    let safe_title = serde_json::to_string(title).expect("a string is serializable");
    let markdown = |created: Option<&str>| {
        let stamp = created
            .map(|value| format!("{CREATED_KEY}: {value}\n"))
            .unwrap_or_default();
        format!(
            "---\ntitle: {safe_title}\nllm_wiki_memo_id: {}\n{stamp}---\n\n{body}",
            input.operation_id
        )
    };
    let saved = note_directory(&app.vault, !assets.is_empty()).and_then(|root| {
        let _guard = EDIT_LOCK.lock().map_err(|_| ())?;
        if let Some((path, original)) = memo_file(&root, input.operation_id)? {
            // Keep idempotent retries from creating another file under a new title.
            let (_, _, metadata) = memo_parts(&original).ok_or(())?;
            let stamp = metadata
                .get(CREATED_KEY)
                .and_then(serde_yaml::Value::as_str);
            return if original == markdown(stamp) {
                memo_path(&path).ok_or(())
            } else {
                Err(())
            };
        }
        let now = chrono::Local::now();
        let filename = document_filename::dated_stem(
            title,
            if input.locale.starts_with("ko") {
                "메모"
            } else {
                "Memo"
            },
            now.date_naive(),
        );
        let path = document_filename::available(&root.join("Knowledge/Notes"), &filename)
            .map_err(|_| ())?;
        let relative = memo_path(&path).ok_or(())?;
        let adapter = MarkdownVaultAdapter::new(&app.db_path, &root, app.semantic.clone());
        for asset in assets.values() {
            write_asset(&root.join("Knowledge/Notes"), asset)?;
        }
        adapter
            .publish(&relative, None, &markdown(Some(&now.to_rfc3339())))
            .map_err(|_| ())?;
        Ok(relative)
    });
    let Ok(path) = saved else {
        return failure(409, "note_save_failed");
    };
    NativeResponse {
        status: 200,
        body: json!({"title":title,"path":path}),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{vault, vault_navigation, NativeOperation};
    use super::*;

    fn dated_path(title: &str) -> String {
        format!(
            "Knowledge/Notes/{} {title}.md",
            chrono::Local::now().format("%y%m%d")
        )
    }

    fn application() -> (tempfile::TempDir, NativeApplication) {
        let root = tempfile::tempdir().unwrap();
        let app = NativeApplication::isolated(
            &root.path().join("vault"),
            &root.path().join("state.sqlite3"),
        )
        .unwrap();
        (root, app)
    }

    #[tokio::test]
    async fn notepad_workflow_saves_and_browses_exact_note_without_overwriting() {
        let (_root, app) = application();
        let id = uuid::Uuid::new_v4();
        let write = |body| {
            app.execute_workflow(NativeOperation {
                name: "notepad.save".into(),
                input: json!({"operationId":id,"text":body}),
            })
        };
        let body = "\n  1. 이번 주 결정입니다. 뒤에 이어지는 긴 본문.\n\n세부 내용  ";
        let result = write(body).await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(result.body["title"], "이번 주 결정입니다.");
        let path = result.body["path"].as_str().unwrap();
        assert!(path.starts_with("Knowledge/Notes/"));
        let stored = std::fs::read_to_string(app.vault.join(path)).unwrap();
        assert_eq!(stored.split_once("\n---\n\n").unwrap().1, body);
        assert_eq!(write(body).await.status, 200);
        assert_eq!(write("different text").await.status, 409);
        assert_eq!(write("  ").await.status, 400);
        assert_eq!(
            std::fs::read_to_string(app.vault.join(path)).unwrap(),
            stored
        );
        let listing = vault_navigation::browse(&app.vault).unwrap();
        assert!(listing["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["path"] == path && note["title"] == "이번 주 결정입니다."));
        vault::index(&app.db_path, &app.vault, &app.semantic, false, false).unwrap();
        let search = vault::search(&app.db_path, &app.semantic, "세부 내용", 20, 0, false).unwrap();
        assert!(search["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["path"] == path));
    }

    #[tokio::test]
    async fn named_memos_keep_their_identity_and_never_overwrite_a_duplicate_title() {
        let (_root, app) = application();
        let id = uuid::Uuid::new_v4();
        let legacy = uuid::Uuid::new_v4();
        let first = save(
            &app,
            json!({"operationId":id,"title":"회의: 내용","text":"First"}),
        )
        .await;
        let second = save(
            &app,
            json!({"operationId":uuid::Uuid::new_v4(),"title":"회의: 내용","text":"Second"}),
        )
        .await;
        assert_eq!(first.body["path"], dated_path("회의 내용"));
        assert_eq!(second.body["path"], dated_path("회의 내용 (2)"));
        let file = app.vault.join(first.body["path"].as_str().unwrap());
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains(&format!("llm_wiki_memo_id: {id}")));
        let legacy_name = app.vault.join(format!("Knowledge/Notes/{legacy}.md"));
        std::fs::write(&legacy_name, "---\ntitle: Legacy\n---\n\nOld content").unwrap();
        assert_eq!(
            open(&app, &json!({"id":legacy})).body["text"],
            "Old content"
        );
        let current = open(&app, &json!({"id":id})).body;
        let changes = save(
            &app,
            json!({"operationId":uuid::Uuid::new_v4(),"text":"Edited","edit":{
                "id":id,"title":"Renamed title","expectedHash":current["hash"]
            }}),
        )
        .await;
        assert_eq!(changes.body["path"], first.body["path"]);
        assert_eq!(open(&app, &json!({"id":id})).body["title"], "Renamed title");
        assert!(legacy_name.exists());
    }

    fn screenshot(id: u32, data: &str) -> Value {
        json!({"id":id,"name":"capture.png","mediaType":"image/png","data":data})
    }
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+j8ioAAAAASUVORK5CYII=";
    const PNG_2: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==";

    #[tokio::test]
    async fn notepad_publishes_original_images_in_caret_order_and_vault_can_read_them() {
        let (_root, app) = application();
        let id = uuid::Uuid::new_v4();
        let input = json!({"operationId":id,"locale":"ko","text":"제목\n전[[screenshot:2]]사이[[screenshot:1]]후",
            "attachments":[screenshot(1, PNG),screenshot(2, PNG_2)]});
        let result = save(&app, input.clone()).await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(result.body["title"], "제목");
        let path = result.body["path"].as_str().unwrap();
        let stored = std::fs::read_to_string(app.vault.join(path)).unwrap();
        assert!(stored.contains("전![스크린샷 2](assets/"));
        assert!(stored.contains(")사이![스크린샷 1](assets/"));
        assert!(stored.ends_with(")후"));
        assert!(!stored.contains("[[screenshot:"));
        for (part, expected) in stored.split("](assets/").skip(1).zip([PNG_2, PNG]) {
            let (file, _) = part.split_once(')').unwrap();
            let read =
                vault_navigation::image(&app.vault, path, &format!("assets/{file}")).unwrap();
            assert_eq!(read["dataUrl"], format!("data:image/png;base64,{expected}"));
        }
        assert_eq!(save(&app, input).await.status, 200);
        assert_eq!(
            std::fs::read_dir(app.vault.join("Knowledge/Notes/assets"))
                .unwrap()
                .count(),
            2
        );
    }

    #[tokio::test]
    async fn notepad_organizes_context_with_the_existing_image_provider_and_keeps_each_local_embed()
    {
        let (_root, app) = application();
        let reply = json!({"title":"Review outcomes","blocks":[
            {"heading":"Result","text":"The second screenshot shows the result","images":[{"id":2,"alt":"Result panel"}]},
            {"heading":"Setup","text":"The first screenshot shows configuration","images":[{"id":1,"alt":"Setup panel"}]}
        ]});
        let provider = super::super::knowledge_revision_chat::tests::provider(
            &app.settings_path,
            reply.clone(),
        )
        .await;
        let input = json!({"operationId":uuid::Uuid::new_v4(),"organize":true,
            "text":"Setup [[screenshot:1]] Result [[screenshot:2]]",
            "attachments":[screenshot(1, PNG),screenshot(2,PNG_2)]});
        let result = app
            .execute_workflow(NativeOperation {
                name: "notepad.save".into(),
                input: input.clone(),
            })
            .await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(result.body["title"], "Review outcomes");
        let request = provider.await.unwrap();
        assert!(request.contains("notepad_organization"));
        assert!(request.contains("Setup [[screenshot:1]] Result [[screenshot:2]]"));
        assert!(request.contains(&format!("data:image/png;base64,{PNG}")));
        assert!(request.contains(&format!("data:image/png;base64,{PNG_2}")));
        let stored =
            std::fs::read_to_string(app.vault.join(result.body["path"].as_str().unwrap())).unwrap();
        assert!(stored.contains("shows the result\n\n![Result panel](assets/"));
        assert!(stored.contains("shows configuration\n\n![Setup panel](assets/"));
        assert!(stored.find("![Result panel]").unwrap() < stored.find("![Setup panel]").unwrap());

        let mut invalid = reply;
        invalid["blocks"][1]["images"][0]["id"] = json!(2);
        let provider =
            super::super::knowledge_revision_chat::tests::provider(&app.settings_path, invalid)
                .await;
        let mut input = input;
        let failure_id = uuid::Uuid::new_v4();
        input["operationId"] = json!(failure_id);
        assert_eq!(save(&app, input).await.status, 422);
        provider.await.unwrap();
        assert!(!app
            .vault
            .join(format!("Knowledge/Notes/{failure_id}.md"))
            .exists());
    }

    #[tokio::test]
    async fn notepad_rejects_non_raster_payloads_and_duplicate_markers_before_writing() {
        let (_root, app) = application();
        for (text, data) in [
            ("[[screenshot:1]]", "PHN2Zz4="),
            ("[[screenshot:1]][[screenshot:1]]", PNG),
        ] {
            assert_eq!(
                save(
                    &app,
                    json!({"operationId":uuid::Uuid::new_v4(),"text":text,
              "attachments":[screenshot(1,data)]})
                )
                .await
                .status,
                400
            );
        }
        assert!(!app.vault.join("Knowledge/Notes").exists());
    }

    #[test]
    fn lists_creation_days_and_pages_search_without_splitting_ties() {
        let (_root, app) = application();
        let root = note_directory(&app.vault, false).unwrap();
        let directory = root.join("Knowledge/Notes");
        for index in 1..=33 {
            let id = uuid::Uuid::from_u128(index);
            let day = if index == 1 { "261213" } else { "261214" };
            std::fs::write(
                directory.join(format!("{day} Note {index}.md")),
                format!("---\ntitle: Note {index}\nllm_wiki_memo_id: {id}\n{CREATED_KEY}: 2026-12-14T10:00:00-06:00\n---\n\nshared term"),
            ).unwrap();
        }
        let first = list(&app, &json!({"query":"shared term"})).body;
        let notes = first["notes"].as_array().unwrap();
        assert_eq!(notes.len(), MEMO_LIMIT);
        assert_eq!(notes[0]["id"], uuid::Uuid::from_u128(33).to_string());
        assert!(notes.iter().all(|note| note["createdDate"] == "2026-12-14"));
        // Deleting the boundary note between calls must not reset or skip a page.
        std::fs::remove_file(directory.join("261214 Note 4.md")).unwrap();
        let second = list(
            &app,
            &json!({"query":"shared term","cursor":first["nextCursor"]}),
        )
        .body;
        let older = second["notes"].as_array().unwrap();
        assert_eq!(older.len(), 3);
        assert_eq!(older[0]["id"], uuid::Uuid::from_u128(3).to_string());
        assert_eq!(older[2]["createdDate"], "2026-12-13");
        assert!(second["nextCursor"].is_null());
        assert!(list(&app, &json!({"query":"unmatched"})).body["nextCursor"].is_null());
    }

    #[tokio::test]
    async fn recent_memo_search_and_edits_are_scoped_and_preserve_attachments_and_metadata() {
        let (_root, app) = application();
        assert_eq!(list(&app, &json!({})).body["notes"], json!([]));
        let first = uuid::Uuid::new_v4();
        let second = uuid::Uuid::new_v4();
        let path = dated_path("회의 메모");
        assert_eq!(save(&app,json!({"operationId":first,"text":"회의 메모\n검색 키워드 [[screenshot:1]]","attachments":[screenshot(1,PNG)]})).await.status,200);
        assert_eq!(
            save(&app, json!({"operationId":second,"text":"Another memo"}))
                .await
                .status,
            200
        );
        let notes = list(&app, &json!({})).body["notes"].clone();
        assert_eq!(notes.as_array().unwrap().len(), 2);
        std::fs::write(app.vault.join("Knowledge/Not a memo.md"), "검색 키워드").unwrap();
        std::fs::write(
            app.vault.join("Knowledge/Notes/Not a memo.md"),
            "---\ntitle: Irrelevant\n---\n\n검색 키워드",
        )
        .unwrap();
        let matches = list(&app, &json!({"query":"회의 키워드"})).body;
        assert_eq!(
            matches["notes"],
            json!([{"id":first,"title":"회의 메모","createdDate":chrono::Local::now().date_naive().to_string()}])
        );
        assert_eq!(
            list(&app, &json!({"query":"another"})).body["notes"][0]["id"],
            second.to_string()
        );
        let raw = std::fs::read_to_string(app.vault.join(&path))
            .unwrap()
            .replacen("---\n", "---\ntags: [work]\n", 1);
        std::fs::write(app.vault.join(&path), raw).unwrap();
        let original = open(&app, &json!({"id":first})).body;
        let edit = json!({"operationId":uuid::Uuid::new_v4(),"text":format!("{}\nChanged",original["text"].as_str().unwrap()),
            "edit":{"id":first,"expectedHash":original["hash"],"title":"변경함"}});
        let modified = save(&app, edit.clone()).await;
        assert_eq!(modified.status, 200, "{}", modified.body);
        assert_eq!(modified.body["path"], path);
        assert_ne!(modified.body["hash"], original["hash"]);
        assert!(modified.body["text"]
            .as_str()
            .unwrap()
            .contains("](assets/"));
        assert_eq!(
            save(&app, edit).await.status,
            200,
            "retry of exact same bytes"
        );
        let raw = std::fs::read_to_string(app.vault.join(&path)).unwrap();
        assert_eq!(
            memo_parts(&raw).unwrap().2.get("tags").unwrap()[0].as_str(),
            Some("work")
        );
        assert_eq!(
            vault_navigation::image(
                &app.vault,
                &path,
                raw.split_once("](assets/")
                    .map(|(_, s)| format!("assets/{}", s.split_once(')').unwrap().0))
                    .as_deref()
                    .unwrap()
            )
            .unwrap()["dataUrl"],
            format!("data:image/png;base64,{PNG}")
        );
        assert_eq!(open(&app, &json!({"id":"../../Not a memo.md"})).status, 404);
    }

    #[tokio::test]
    async fn memo_edit_refuses_to_overwrite_concurrent_external_edit_or_missing_file() {
        let (_root, app) = application();
        let id = uuid::Uuid::new_v4();
        assert_eq!(
            save(&app, json!({"operationId":id,"text":"Original"}))
                .await
                .status,
            200
        );
        let old = open(&app, &json!({"id":id})).body;
        let edit = json!({"operationId":uuid::Uuid::new_v4(),"text":"My new text","edit":{
            "id":id,"title":"My new title","expectedHash":old["hash"]
        }});
        let path = app.vault.join(dated_path("Original"));
        let external = format!(
            "---\r\ntitle: Original\r\nllm_wiki_memo_id: {id}\r\n---\r\n\r\nChanged in Obsidian"
        );
        std::fs::write(&path, &external).unwrap();
        let result = save(&app, edit.clone()).await;
        assert_eq!(result.body["detail"], "note_changed");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), external);
        assert_eq!(
            open(&app, &json!({"id":id})).body["text"],
            "Changed in Obsidian"
        );
        std::fs::remove_file(&path).unwrap();
        assert_eq!(save(&app, edit).await.body["detail"], "note_changed");
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn memo_confirmed_overwrite_applies_only_to_the_version_that_triggered_the_prompt() {
        let (_root, app) = application();
        let id = uuid::Uuid::new_v4();
        assert_eq!(
            save(&app, json!({"operationId":id,"text":"Original"}))
                .await
                .status,
            200
        );
        let path = app.vault.join(dated_path("Original"));
        let original = open(&app, &json!({"id":id})).body;
        let mut edit = json!({"operationId":uuid::Uuid::new_v4(),"text":"My edits",
            "edit":{"id":id,"title":"Original","expectedHash":original["hash"]}});
        let v1 = format!("---\ntitle: Original\nllm_wiki_memo_id: {id}\n---\n\nExternal edit one");
        let v2 = format!("---\ntitle: Original\nllm_wiki_memo_id: {id}\n---\n\nExternal edit two");
        std::fs::write(&path, &v1).unwrap();
        let conflict = save(&app, edit.clone()).await;
        assert_eq!(conflict.body["currentHash"], digest(v1.as_bytes()));
        edit["edit"]["expectedHash"] = conflict.body["currentHash"].clone();
        std::fs::write(&path, &v2).unwrap();
        let conflict_again = save(&app, edit.clone()).await;
        assert_eq!(conflict_again.status, 409);
        assert_eq!(conflict_again.body["currentHash"], digest(v2.as_bytes()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), v2);
        edit["edit"]["expectedHash"] = conflict_again.body["currentHash"].clone();
        assert_eq!(save(&app, edit).await.status, 200);
        assert_eq!(open(&app, &json!({"id":id})).body["text"], "My edits");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn notepad_does_not_follow_a_symlinked_knowledge_directory() {
        let (root, app) = application();
        let other = root.path().join("other");
        std::fs::create_dir(&other).unwrap();
        std::os::unix::fs::symlink(&other, app.vault.join("Knowledge")).unwrap();
        let result = save(
            &app,
            json!({"operationId":uuid::Uuid::new_v4(),"text":"Keep this inside"}),
        )
        .await;
        assert_eq!(result.status, 409);
        assert_eq!(std::fs::read_dir(other).unwrap().count(), 0);
    }

    #[test]
    fn notepad_title_handles_headings_and_long_unicode() {
        assert_eq!(note_title(" ## A short title\nBody."), "A short title");
        assert_eq!(note_title("- first line! then later."), "first line!");
        let title = note_title(&"메".repeat(200));
        assert_eq!(title.chars().count(), 90);
        assert!(title.ends_with('…'));
    }
}
