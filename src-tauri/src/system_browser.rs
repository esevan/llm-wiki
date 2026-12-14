fn web_url(raw: &str) -> Result<tauri::Url, String> {
    let (scheme, _) = raw.split_once("://").ok_or("Expected a web URL")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return Err("Expected a web URL".into());
    }
    let url = tauri::Url::parse(raw).map_err(|_| "Invalid web URL")?;
    if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err("Invalid web URL".into());
    }
    Ok(url)
}

#[tauri::command]
pub async fn open_in_system_browser(url: String) -> Result<(), String> {
    let url = web_url(&url)?;
    tauri::async_runtime::spawn_blocking(move || open_url(url.as_str()))
        .await
        .map_err(|_| "Could not open the system browser".to_string())?
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let launcher = "/usr/bin/open";
    #[cfg(target_os = "linux")]
    let launcher = "xdg-open";

    let status = std::process::Command::new(launcher)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|_| "Could not open the system browser")?;
    if status.success() {
        Ok(())
    } else {
        Err("Could not open the system browser".into())
    }
}

#[cfg(target_os = "windows")]
fn open_url(url: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    // ShellExecuteW uses the registered URL handler without interpreting a command line.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            wide_url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("Could not open the system browser".into())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn open_url(_: &str) -> Result<(), String> {
    Err("Opening the system browser is not supported on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::web_url;

    #[test]
    fn system_browser_accepts_only_absolute_web_urls() {
        for bad in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "//example.test",
            "https:example.test",
            "https://",
            "https://user:secret@example.test",
            "mailto:hello@example.test",
        ] {
            assert!(web_url(bad).is_err(), "{bad}");
        }
        let url = web_url("HTTPS://example.test/search?q=a%20b&mode=view#result").unwrap();
        assert_eq!(
            url.as_str(),
            "https://example.test/search?q=a%20b&mode=view#result"
        );
        assert!(web_url("http://localhost:8123/report").is_ok());
    }
}
