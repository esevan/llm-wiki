//! Single bounded JSON-RPC exchange with the application-owned filesystem broker.
use super::{clean, MAX_FRAME};
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub(super) async fn filesystem_call(method: &str, params: Value) -> Result<Value, String> {
    let mut cmd = tokio::process::Command::new(
        std::env::current_exe().map_err(|_| "Application executable unavailable")?,
    );
    cmd.arg("--input-plugin-worker");
    // Do not pass API keys or inherited provider credentials through the IPC
    // environment. The executable is always the application itself.
    cmd.env_clear();
    for name in ["PATH", "SYSTEMROOT", "WINDIR", "TEMP", "TMP", "TMPDIR"] {
        if let Some(v) = std::env::var_os(name) {
            cmd.env(name, v);
        }
    }
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|_| "Plugin process failed to start")?;
    let mut stdin = child.stdin.take().ok_or("Plugin stdin unavailable")?;
    let stdout = child.stdout.take().ok_or("Plugin stdout unavailable")?;
    let request =
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}).to_string() + "\n";
    if request.len() > MAX_FRAME {
        return Err("IPC request exceeds size limit".into());
    }
    tokio::time::timeout(Duration::from_secs(15), async move {
        stdin
            .write_all(request.as_bytes())
            .await
            .map_err(|_| "Plugin stdin failed")?;
        drop(stdin);
        let mut buffer = Vec::new();
        stdout
            .take((MAX_FRAME + 1) as u64)
            .read_to_end(&mut buffer)
            .await
            .map_err(|_| "Plugin stdout failed")?;
        if buffer.len() > MAX_FRAME {
            return Err("Plugin response exceeds size limit".into());
        }
        if !child
            .wait()
            .await
            .map_err(|_| "Plugin process failed")?
            .success()
        {
            return Err("Plugin process exited with an error".into());
        }
        let value: Value =
            serde_json::from_slice(&buffer).map_err(|_| "Invalid JSON-RPC plugin response")?;
        if value["jsonrpc"] != "2.0" || value["id"] != 1 {
            return Err("Invalid plugin response ID".into());
        }
        if let Some(message) = value.pointer("/error/message").and_then(Value::as_str) {
            return Err(clean(message, 300));
        }
        value
            .get("result")
            .cloned()
            .ok_or("Missing plugin result".into())
    })
    .await
    .map_err(|_| "Plugin process timed out")?
}
