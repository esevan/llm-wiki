use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

pub(super) fn stem(title: &str, fallback: &str) -> String {
    // Leave room for an extension, duplicate suffix and atomic-write temp name.
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*#[]^".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut name = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut boundary = name.len().min(120);
    while !name.is_char_boundary(boundary) {
        boundary -= 1;
    }
    name.truncate(boundary);
    let name = name.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if name.is_empty() {
        return fallback.into();
    }
    let device = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let numbered_device = |prefix: &str| {
        device.strip_prefix(prefix).is_some_and(|n| {
            matches!(
                n,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    };
    if matches!(
        device.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered_device("COM")
        || numbered_device("LPT")
    {
        format!("_{name}")
    } else {
        name.into()
    }
}

pub(super) fn dated_stem(title: &str, fallback: &str, date: chrono::NaiveDate) -> String {
    format!("{} {}", date.format("%y%m%d"), stem(title, fallback))
}

pub(super) fn has_title(candidate: &str, title_stem: &str) -> bool {
    let is_match = |candidate: &str| {
        candidate == title_stem
            || candidate
                .strip_prefix(title_stem)
                .and_then(|suffix| suffix.strip_prefix(" ("))
                .and_then(|suffix| suffix.strip_suffix(')'))
                .is_some_and(|n| n.parse::<usize>().is_ok())
    };
    is_match(candidate)
        || candidate.split_once(' ').is_some_and(|(date, title)| {
            date.len() == 6
                && date.bytes().all(|b| b.is_ascii_digit())
                && chrono::NaiveDate::parse_from_str(date, "%y%m%d").is_ok()
                && is_match(title)
        })
}

pub(super) fn available(directory: &Path, stem: &str) -> io::Result<PathBuf> {
    // Respect case-insensitive names even when this Vault is on a Linux host.
    let occupied = std::fs::read_dir(directory)?
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().to_lowercase()))
        .collect::<io::Result<HashSet<_>>>()?;
    for number in 1..=10_000 {
        let name = if number == 1 {
            format!("{stem}.md")
        } else {
            format!("{stem} ({number}).md")
        };
        if occupied.contains(&name.to_lowercase()) {
            continue;
        }
        let path = directory.join(name);
        match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
            Ok(_) => {}
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unicode_and_strips_unsafe_filename_characters() {
        assert_eq!(stem("  회의: 보고서/초안? ", "Memo"), "회의 보고서 초안");
        assert_eq!(stem("...\\/:*?", "Memo"), "Memo");
        assert_eq!(stem("CON.backup", "Memo"), "_CON.backup");
        assert_eq!(stem("LPT².txt", "Memo"), "_LPT².txt");
        assert_eq!(stem(&"한".repeat(80), "Memo").len(), 120);
    }

    #[test]
    fn formats_a_local_date_prefix_and_recognizes_older_retry_paths() {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 1, 4).unwrap();
        assert_eq!(dated_stem("회의: 메모", "메모", date), "260104 회의 메모");
        assert!(has_title("260103 회의 메모 (2)", "회의 메모"));
        assert!(has_title("회의 메모", "회의 메모"));
        assert!(!has_title("261331 회의 메모", "회의 메모"));
        assert!(!has_title("260104 회의 메모 extra", "회의 메모"));
    }

    #[test]
    fn duplicate_names_do_not_replace_existing_files() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("Daily.md"), "existing").unwrap();
        std::fs::create_dir(root.path().join("daily (2).md")).unwrap();
        assert_eq!(
            available(root.path(), "daily")
                .unwrap()
                .file_name()
                .unwrap(),
            "daily (3).md"
        );
    }
}
