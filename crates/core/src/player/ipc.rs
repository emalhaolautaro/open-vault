use std::path::Path;

/// Parses an `mpv` JSON IPC numeric property reply like `{"data":123.45,"error":"success"}`.
pub fn parse_mpv_number_reply(line: &str) -> Option<f64> {
    let val: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    if val.get("error").and_then(|e| e.as_str()) != Some("success") {
        return None;
    }
    let num = val.get("data").and_then(|d| d.as_f64())?;
    num.is_finite().then_some(num)
}

#[cfg(unix)]
async fn query_property(
    reader: &mut tokio::io::BufReader<tokio::net::unix::ReadHalf<'_>>,
    writer: &mut tokio::net::unix::WriteHalf<'_>,
    property: &str,
) -> Option<f64> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

    let cmd = format!("{{\"command\":[\"get_property\",\"{property}\"]}}\n");
    writer.write_all(cmd.as_bytes()).await.ok()?;
    writer.flush().await.ok()?;

    let mut line = String::new();
    for _ in 0..16 {
        line.clear();
        let n = reader.read_line(&mut line).await.ok()?;
        if n == 0 {
            return None;
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim())
            && val.get("event").is_some()
        {
            continue;
        }
        return parse_mpv_number_reply(&line);
    }
    None
}

/// Queries `(time_pos_secs, duration_secs)` from an active `mpv` JSON IPC socket.
#[cfg(unix)]
pub async fn query_mpv_progress(ipc_path: &Path) -> Option<(u64, u64)> {
    let mut stream = tokio::net::UnixStream::connect(ipc_path).await.ok()?;
    let (read_half, mut write_half) = stream.split();
    let mut reader = tokio::io::BufReader::new(read_half);

    let pos = query_property(&mut reader, &mut write_half, "time-pos").await?;
    let dur = query_property(&mut reader, &mut write_half, "duration").await?;
    if pos < 0.0 || dur <= 0.0 {
        return None;
    }
    Some((pos as u64, dur as u64))
}

#[cfg(not(unix))]
pub async fn query_mpv_progress(_ipc_path: &Path) -> Option<(u64, u64)> {
    None
}
