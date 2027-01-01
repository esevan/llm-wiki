//! Built-in file producer: bounded reads and exact-source archival. This
//! module also serves the separate executable mode; it cannot mutate Tasks.
use super::{digest, Scan, ARCHIVE, MAX_FRAME, MAX_IMAGE};
#[cfg(test)]
use super::{Candidate, MAX_TEXT};
#[cfg(test)]
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::{BufRead, Read, Write},
    path::{Component, Path, PathBuf},
};

pub(super) fn folder(settings: &Value) -> Result<PathBuf, String> {
    let path = Path::new(
        settings["directory"]
            .as_str()
            .ok_or("Missing drop folder")?,
    );
    if !path.is_absolute()
        || fs::symlink_metadata(path)
            .map_err(|_| "Drop folder unavailable")?
            .file_type()
            .is_symlink()
    {
        return Err("Drop folder must be an existing non-symlink directory".into());
    }
    let root = path.canonicalize().map_err(|_| "Drop folder unavailable")?;
    if !root.is_dir() || root.parent().is_none() {
        return Err("Choose a dedicated drop folder".into());
    }
    Ok(root)
}
#[cfg(test)]
fn safe_file(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|x| matches!(x, Component::Normal(_)))
    {
        return Err("Invalid relative file path".into());
    }
    let mut path = root.to_path_buf();
    for part in relative.components() {
        let Component::Normal(name) = part else {
            unreachable!()
        };
        if name.to_string_lossy().starts_with('.') {
            return Err("Hidden paths are not imported".into());
        }
        path.push(name);
        let meta = fs::symlink_metadata(&path).map_err(|_| "File unavailable")?;
        if meta.file_type().is_symlink() {
            return Err("Symbolic links are not imported".into());
        }
    }
    if !path.is_file()
        || !path
            .canonicalize()
            .map_err(|_| "File unavailable")?
            .starts_with(root)
    {
        return Err("File is outside the drop folder".into());
    }
    Ok(path)
}
#[cfg(test)]
fn read_bounded(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|_| "Could not open file")?;
    let meta = file
        .metadata()
        .map_err(|_| "Could not read file metadata")?;
    if !meta.is_file() || meta.len() > max as u64 {
        return Err("Unsupported file or size limit exceeded".into());
    }
    let mut out = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| "Could not read file")?;
    if out.len() > max {
        return Err("File size limit exceeded".into());
    }
    Ok(out)
}
#[cfg(test)]
pub(super) fn file_candidate(root: &Path, rel: &str) -> Result<Candidate, String> {
    let path = safe_file(root, rel)?;
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let media = match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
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
        return Err("Unsupported file type; left in drop folder".into());
    }
    let raw = read_bounded(&path, if media.is_some() { MAX_IMAGE } else { MAX_TEXT })?;
    let content_hash = digest(&[&raw]);
    let root_id = root.to_string_lossy();
    let external_id = digest(&[root_id.as_bytes(), rel.as_bytes(), content_hash.as_bytes()]);
    let (text, image) = if let Some(media) = media {
        let name = path
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Non-UTF-8 file name")?;
        let img = json!({"name":name,"mediaType":media,"data":STANDARD.encode(&raw)});
        crate::adapters::sqlite::input_images::validate_all(&json!({"images":[img.clone()]}))?;
        (String::new(), Some(img))
    } else {
        let text = std::str::from_utf8(&raw)
            .map_err(|_| "Only UTF-8 text is supported")?
            .to_owned();
        if text.contains('\0') || text.trim().is_empty() {
            return Err("Empty or binary text file".into());
        }
        (text, None)
    };
    Ok(Candidate {
        external_id,
        label: rel.into(),
        text,
        image,
        receipt: json!({"relativePath":rel,"digest":content_hash,"rootDigest":digest(&[root_id.as_bytes()])}),
    })
}
fn scan_files(settings: &Value, known: &BTreeSet<String>) -> Result<Scan, String> {
    let root = folder(settings)?;
    let access = super::broker::DirectorySession::new(root)?;
    let bytes = super::BUILTIN_MODULE;
    let hash = super::digest(&[bytes]);
    let value = super::sandbox::execute_scoped(
        &hash,
        bytes,
        &json!({"version":1,"method":"scan","params":{"version":1,"settings":settings,"known":known}}),
        Some(access),
    )?;
    serde_json::from_value(value).map_err(|_| "Invalid filesystem guest result".into())
}
pub(super) fn acknowledge_file(settings: &Value, receipt: &Value) -> Result<Value, String> {
    let root = folder(settings)?;
    if receipt["rootDigest"].as_str() != Some(digest(&[root.to_string_lossy().as_bytes()]).as_str())
    {
        return Err("Source directory changed after scan; source retained".into());
    }
    let rel = receipt["relativePath"].as_str().ok_or("Invalid receipt")?;
    let expected = receipt["digest"]
        .as_str()
        .filter(|v| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Invalid receipt digest")?;
    let rel_path = Path::new(rel);
    if !rel_path
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err("Invalid receipt path".into());
    }
    use cap_std::{
        ambient_authority,
        fs::{Dir, OpenOptions},
    };
    let dir =
        Dir::open_ambient_dir(&root, ambient_authority()).map_err(|_| "Drop folder unavailable")?;
    // Resolve each parent beneath the capability root and reject hidden paths
    // and symbolic links; subsequent operations are also capability-scoped.
    let mut parent = PathBuf::new();
    for part in rel_path.components() {
        let Component::Normal(name) = part else {
            return Err("Invalid receipt path".into());
        };
        if name.to_string_lossy().starts_with('.') {
            return Err("Hidden paths are not imported".into());
        }
        parent.push(name);
        if parent != rel_path
            && dir
                .symlink_metadata(&parent)
                .map_err(|_| "Source parent unavailable")?
                .is_symlink()
        {
            return Err("Symbolic links are not imported".into());
        }
    }
    match dir.create_dir(ARCHIVE) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(_) => return Err("Could not create processed folder".into()),
    }
    if dir
        .symlink_metadata(ARCHIVE)
        .map_err(|_| "Processed folder unavailable")?
        .is_symlink()
    {
        return Err("Invalid processed folder".into());
    }
    let archive = dir
        .open_dir(ARCHIVE)
        .map_err(|_| "Processed folder unavailable")?;
    let archive_id = digest(&[rel.as_bytes(), expected.as_bytes()]);
    let original = rel_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let end = original
        .char_indices()
        .map(|(i, _)| i)
        .take_while(|i| *i <= 100)
        .last()
        .unwrap_or(0);
    let original = if original.len() > 100 {
        &original[..end]
    } else {
        original
    };
    let archive_name = format!("{}-{}", &archive_id[..32], original);
    let dest = Path::new(&archive_name);
    let read = |scope: &Dir, path: &Path| -> Result<Vec<u8>, String> {
        let metadata = scope
            .symlink_metadata(path)
            .map_err(|_| "File unavailable")?;
        if !metadata.is_file() || metadata.is_symlink() || metadata.len() > MAX_IMAGE as u64 {
            return Err("Unsupported file or size limit exceeded".into());
        }
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use cap_std::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let file = scope
            .open_with(path, &options)
            .map_err(|_| "Could not open file")?;
        if !file.metadata().map_err(|_| "File unavailable")?.is_file() {
            return Err("Not a regular file".into());
        }
        let mut data = Vec::new();
        file.take(MAX_IMAGE as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| "Could not read file")?;
        if data.len() > MAX_IMAGE {
            return Err("File size limit exceeded".into());
        }
        Ok(data)
    };
    let verify = |scope: &Dir, path: &Path| -> Result<bool, String> {
        Ok(digest(&[&read(scope, path)?]) == expected)
    };
    if dir.symlink_metadata(rel_path).is_err() && verify(&archive, dest).unwrap_or(false) {
        return Ok(json!({"acknowledged":true}));
    }
    let snapshot = read(&dir, rel_path)?;
    if digest(&[&snapshot]) != expected {
        return Err("Source changed after scan; retained".into());
    }
    if archive.symlink_metadata(dest).is_ok() {
        if !verify(&archive, dest)? {
            return Err("Processed file conflicts; source retained".into());
        }
    } else {
        let temporary = format!(".partial-{}", uuid::Uuid::new_v4());
        let written = (|| -> Result<(), String> {
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            let mut file = archive
                .open_with(&temporary, &options)
                .map_err(|_| "Could not create archive")?;
            file.write_all(&snapshot)
                .and_then(|_| file.sync_all())
                .map_err(|_| "Could not write archive")?;
            match archive.hard_link(&temporary, &archive, dest) {
                Ok(()) => Ok(()),
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists && verify(&archive, dest)? =>
                {
                    Ok(())
                }
                Err(_) => Err("Could not publish archive; source retained".into()),
            }
        })();
        let _ = archive.remove_file(&temporary);
        written?;
    }
    archive
        .open(dest)
        .and_then(|f| f.sync_all())
        .map_err(|_| "Could not sync archive; source retained")?;
    #[cfg(unix)]
    archive
        .try_clone()
        .and_then(|d| d.into_std_file().sync_all())
        .map_err(|_| "Could not sync archive directory; source retained")?;
    // Atomically claim the directory entry before deleting. If it was
    // replaced after reading, restore without overwriting any newer file.
    let pending = format!(".pending-{}", uuid::Uuid::new_v4());
    dir.rename(rel_path, &archive, &pending)
        .map_err(|_| "Could not move source into protected archive")?;
    if !verify(&archive, Path::new(&pending)).unwrap_or(false) {
        if archive.hard_link(&pending, &dir, rel_path).is_ok() {
            let _ = archive.remove_file(&pending);
        }
        return Err(
            "Source changed during archival; original retained or protected in processed folder"
                .into(),
        );
    }
    archive
        .remove_file(&pending)
        .map_err(|_| "Source safely archived; could not remove staging file")?;
    Ok(json!({"acknowledged":true}))
}
/// The packaged executable runs this mode without initializing the GUI, DB,
/// Vault, provider credentials, or other app state.
pub fn run_filesystem_stdio() -> Result<(), String> {
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .take((MAX_FRAME + 1) as u64)
        .read_line(&mut line)
        .map_err(|_| "Could not read IPC message")?;
    if line.len() > MAX_FRAME {
        return Err("IPC frame too large".into());
    }
    let v: Value = serde_json::from_str(&line).map_err(|_| "Invalid IPC request")?;
    let id = &v["id"];
    if v["jsonrpc"] != "2.0" || v["params"]["version"] != 1 || !id.is_number() {
        return Err("Unsupported IPC protocol".into());
    }
    let p = &v["params"];
    let result = match v["method"].as_str() {
        Some("scan") => {
            let known: BTreeSet<String> =
                serde_json::from_value(p["known"].clone()).map_err(|_| "Invalid known IDs")?;
            scan_files(&p["settings"], &known)
                .and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string()))
        }
        Some("execute") => {
            use base64::{engine::general_purpose::STANDARD, Engine as _};
            let bytes = STANDARD
                .decode(p["module"].as_str().ok_or("Missing WASM module")?)
                .map_err(|_| "Invalid WASM module encoding")?;
            let directory = p["directory"]
                .as_str()
                .map(|path| {
                    folder(&json!({"directory":path}))
                        .and_then(super::broker::DirectorySession::new)
                })
                .transpose()?;
            // ACK does not get file-read permission. Archival is its own host action.
            if directory.is_some() && p["request"]["method"] != "scan" {
                Err("File capability is available only during scan".into())
            } else {
                let hash = super::digest(&[&bytes]);
                super::sandbox::execute_scoped(&hash, &bytes, &p["request"], directory)
            }
        }
        Some("ack") => acknowledge_file(&p["settings"], &p["receipt"]),
        _ => Err("Unsupported plugin method".into()),
    };
    let response = match result {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err(m) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":m}}),
    };
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", response).map_err(|_| "IPC output failed")?;
    out.flush().map_err(|_| "IPC output failed".into())
}
