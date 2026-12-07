use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

const IPC_TIMEOUT: Duration = Duration::from_secs(2);

/// Parses an `mpv` JSON IPC numeric property reply like `{"data":123.45,"error":"success"}`.
pub fn parse_mpv_number_reply(line: &str) -> Option<f64> {
    let val: Value = serde_json::from_str(line.trim()).ok()?;
    if val.get("error").and_then(Value::as_str) != Some("success") {
        return None;
    }
    let num = val.get("data").and_then(Value::as_f64)?;
    num.is_finite().then_some(num)
}

#[cfg(unix)]
async fn read_mpv_reply(
    reader: &mut tokio::io::BufReader<tokio::net::unix::ReadHalf<'_>>,
) -> Result<Value, String> {
    use tokio::io::AsyncBufReadExt;

    let mut line = String::new();
    for _ in 0..16 {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|e| format!("mpv IPC read error: {e}"))?;
        if n == 0 {
            return Err("mpv IPC closed before reply".to_string());
        }
        if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
            if val.get("event").is_some() {
                continue;
            }
            return Ok(val);
        }
    }
    Err("mpv IPC reply limit exceeded".to_string())
}

/// Sends a JSON IPC command array to `mpv` and verifies `"error": "success"`.
#[cfg(unix)]
pub async fn send_mpv_command(ipc_path: &Path, command: &[Value]) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;

    let payload = format!("{}\n", json!({ "command": command }));
    tokio::time::timeout(IPC_TIMEOUT, async {
        let mut stream = tokio::net::UnixStream::connect(ipc_path)
            .await
            .map_err(|e| format!("failed to connect to mpv IPC: {e}"))?;
        let (read_half, mut write_half) = stream.split();
        let mut reader = tokio::io::BufReader::new(read_half);

        write_half
            .write_all(payload.as_bytes())
            .await
            .map_err(|e| format!("mpv IPC write failed: {e}"))?;
        write_half
            .flush()
            .await
            .map_err(|e| format!("mpv IPC flush failed: {e}"))?;

        let reply = read_mpv_reply(&mut reader).await?;
        match reply.get("error").and_then(Value::as_str) {
            Some("success") => Ok(()),
            Some(err) => Err(format!("mpv IPC error: {err}")),
            None => Err("malformed mpv IPC reply".to_string()),
        }
    })
    .await
    .map_err(|_| "mpv IPC command timed out".to_string())?
}

#[cfg(not(unix))]
pub async fn send_mpv_command(_ipc_path: &Path, _command: &[Value]) -> Result<(), String> {
    Err("mpv Unix IPC is unsupported on this platform".to_string())
}

pub async fn set_mpv_paused(ipc_path: &Path, paused: bool) -> Result<(), String> {
    send_mpv_command(ipc_path, &[json!("set_property"), json!("pause"), json!(paused)]).await
}

pub async fn seek_mpv_relative(ipc_path: &Path, delta_secs: f64) -> Result<(), String> {
    if !delta_secs.is_finite() {
        return Err("invalid non-finite seek delta".to_string());
    }
    send_mpv_command(ipc_path, &[json!("seek"), json!(delta_secs), json!("relative")]).await
}

pub async fn set_mpv_subtitle(ipc_path: &Path, sid: Option<u32>) -> Result<(), String> {
    let target = match sid {
        Some(id) => json!(id),
        None => json!("no"),
    };
    send_mpv_command(ipc_path, &[json!("set_property"), json!("sid"), target]).await
}

pub async fn load_mpv_stream(
    ipc_path: &Path,
    url: &str,
    auth_token: Option<&str>,
) -> Result<(), String> {
    if let Some(tok) = auth_token {
        let clean_tok: String = tok.chars().filter(|c| !matches!(c, '\0' | '\r' | '\n')).collect();
        let hdr = format!("Authorization: Bearer {clean_tok}");
        send_mpv_command(
            ipc_path,
            &[json!("set_property"), json!("http-header-fields"), json!([hdr])],
        )
        .await?;
    }
    send_mpv_command(ipc_path, &[json!("loadfile"), json!(url), json!("replace")]).await
}

#[cfg(unix)]
pub(crate) fn spawn_ipc_stream_bootstrap(ipc_path: PathBuf, target: String, token: String) {
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Write};
        let clean_tok: String = token.chars().filter(|c| !matches!(c, '\0' | '\r' | '\n')).collect();
        let hdr = format!("Authorization: Bearer {clean_tok}");
        let cmd1 = json!({ "command": ["set_property", "http-header-fields", [hdr]] });
        let cmd2 = json!({ "command": ["loadfile", target, "replace"] });
        let payload = format!("{cmd1}\n{cmd2}\n");

        for _ in 0..80 {
            if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(&ipc_path) {
                let _ = stream.set_write_timeout(Some(IPC_TIMEOUT));
                let _ = stream.set_read_timeout(Some(IPC_TIMEOUT));
                if stream.write_all(payload.as_bytes()).is_ok() && stream.flush().is_ok() {
                    let mut reader = BufReader::new(stream);
                    let mut buf = String::new();
                    for _ in 0..4 {
                        buf.clear();
                        if reader.read_line(&mut buf).unwrap_or(0) == 0 {
                            break;
                        }
                    }
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}

#[cfg(not(unix))]
pub(crate) fn spawn_ipc_stream_bootstrap(_ipc_path: PathBuf, _target: String, _token: String) {}

/// Queries `(time_pos_secs, duration_secs)` from an active `mpv` JSON IPC socket.
#[cfg(unix)]
pub async fn query_mpv_progress(ipc_path: &Path) -> Option<(u64, u64)> {
    use tokio::io::AsyncWriteExt;

    tokio::time::timeout(IPC_TIMEOUT, async {
        let mut stream = tokio::net::UnixStream::connect(ipc_path).await.ok()?;
        let (read_half, mut write_half) = stream.split();
        let mut reader = tokio::io::BufReader::new(read_half);

        let mut query = async |prop: &str| -> Option<f64> {
            let cmd = format!("{}\n", json!({ "command": ["get_property", prop] }));
            write_half.write_all(cmd.as_bytes()).await.ok()?;
            write_half.flush().await.ok()?;
            let reply = read_mpv_reply(&mut reader).await.ok()?;
            if reply.get("error").and_then(Value::as_str) != Some("success") {
                return None;
            }
            reply.get("data").and_then(Value::as_f64).filter(|n| n.is_finite())
        };

        let pos = query("time-pos").await?;
        let dur = query("duration").await?;
        (pos >= 0.0 && dur > 0.0).then_some((pos as u64, dur as u64))
    })
    .await
    .ok()?
}

#[cfg(not(unix))]
pub async fn query_mpv_progress(_ipc_path: &Path) -> Option<(u64, u64)> {
    None
}
