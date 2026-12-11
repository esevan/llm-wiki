use super::{NativeApplication, NativeResponse};
use crate::{adapters::vault::MarkdownVaultAdapter, ports::vault_repository::VaultRepository};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NoteInput {
    operation_id: uuid::Uuid,
    text: String,
}

fn note_directory(root: &Path) -> Result<PathBuf, ()> {
    let root = root.canonicalize().map_err(|_| ())?;
    let mut directory = root.clone();
    for component in ["Knowledge", "Notes"] {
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

pub(super) fn save(app: &NativeApplication, input: Value) -> NativeResponse {
    let invalid = || NativeResponse {
        status: 400,
        body: json!({"detail":"invalid_note"}),
    };
    let Ok(input) = serde_json::from_value::<NoteInput>(input) else {
        return invalid();
    };
    let note = input.text.as_str();
    if note.trim().is_empty() || note.len() > 65_536 || note.contains('\0') {
        return invalid();
    }
    let title = note_title(note);
    let safe_title = serde_json::to_string(&title).expect("a string is serializable");
    let markdown = format!("---\ntitle: {safe_title}\n---\n\n{note}");
    let path = format!("Knowledge/Notes/{}.md", input.operation_id);
    let saved = note_directory(&app.vault).and_then(|root| {
        let adapter = MarkdownVaultAdapter::new(&app.db_path, &root, app.semantic.clone());
        adapter
            .publish(&path, None, &markdown)
            .map(|_| ())
            .map_err(|_| ())
    });
    if saved.is_err() {
        return NativeResponse {
            status: 409,
            body: json!({"detail":"note_save_failed"}),
        };
    }
    NativeResponse {
        status: 200,
        body: json!({"title":title,"path":path}),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{vault, vault_navigation, NativeOperation};
    use super::*;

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

    #[cfg(unix)]
    #[test]
    fn notepad_does_not_follow_a_symlinked_knowledge_directory() {
        let (root, app) = application();
        let other = root.path().join("other");
        std::fs::create_dir(&other).unwrap();
        std::os::unix::fs::symlink(&other, app.vault.join("Knowledge")).unwrap();
        let result = save(
            &app,
            json!({"operationId":uuid::Uuid::new_v4(),"text":"Keep this inside"}),
        );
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
