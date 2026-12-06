use std::path::{Path, PathBuf};

use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, SeekFrom};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use crate::torrent::range::{content_type_for, generate_session_token};
pub use crate::torrent::range::{RangeError, parse_byte_range};

const MAX_HEADER_BYTES: usize = 8192;

/// Hardened 127.0.0.1-only HTTP Range server gated by an ephemeral 32-char hex token.
pub struct LocalStreamServer {
    url: String,
    shutdown: Option<oneshot::Sender<()>>,
}

impl LocalStreamServer {
    pub async fn serve_file(path: PathBuf) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind loopback listener: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to read listener addr: {e}"))?
            .port();

        let token = generate_session_token();
        let url = format!("http://127.0.0.1:{port}/{token}/stream");
        let (tx, mut rx) = oneshot::channel::<()>();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        if let Ok((stream, _)) = accepted {
                            let file_path = path.clone();
                            let expected = token.clone();
                            tokio::spawn(async move {
                                let _ = handle_connection(stream, &file_path, &expected).await;
                            });
                        }
                    }
                }
            }
        });

        Ok(Self {
            url,
            shutdown: Some(tx),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for LocalStreamServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

async fn write_error(stream: &mut TcpStream, status: &str, extra_header: Option<&str>) {
    let extra = extra_header.unwrap_or("");
    let resp = format!("HTTP/1.1 {status}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(resp.as_bytes()).await;
}

async fn handle_connection(
    mut stream: TcpStream,
    file_path: &Path,
    expected_token: &str,
) -> Result<(), std::io::Error> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 512];
    while buf.len() < MAX_HEADER_BYTES {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }

    let req = String::from_utf8_lossy(&buf);
    let mut lines = req.lines();
    let Some(request_line) = lines.next() else {
        write_error(&mut stream, "400 Bad Request", None).await;
        return Ok(());
    };
    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(path)) = (parts.next(), parts.next()) else {
        write_error(&mut stream, "400 Bad Request", None).await;
        return Ok(());
    };
    if method != "GET" {
        write_error(&mut stream, "405 Method Not Allowed", None).await;
        return Ok(());
    }

    let expected_path = format!("/{expected_token}/stream");
    if path != expected_path {
        let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let status = if segs.len() == 2 && segs[1] == "stream" {
            "403 Forbidden"
        } else {
            "404 Not Found"
        };
        write_error(&mut stream, status, None).await;
        return Ok(());
    }

    let range_hdr = lines.find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case("range").then(|| v.trim())
    });

    let Ok(mut file) = File::open(file_path).await else {
        write_error(&mut stream, "404 Not Found", None).await;
        return Ok(());
    };
    let total_len = file.metadata().await?.len();
    let content_type = content_type_for(file_path);

    if let Some(range_val) = range_hdr {
        match parse_byte_range(range_val, total_len) {
            Ok((start, end)) => {
                let len = end - start + 1;
                file.seek(SeekFrom::Start(start)).await?;
                let hdr = format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total_len}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
                );
                stream.write_all(hdr.as_bytes()).await?;
                tokio::io::copy(&mut file.take(len), &mut stream).await?;
            }
            Err(RangeError::Unsatisfiable) => {
                let extra = format!("Content-Range: bytes */{total_len}\r\n");
                write_error(&mut stream, "416 Range Not Satisfiable", Some(&extra)).await;
            }
            Err(RangeError::InvalidSyntax) => {
                write_error(&mut stream, "400 Bad Request", None).await;
            }
        }
    } else {
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nContent-Length: {total_len}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(hdr.as_bytes()).await?;
        tokio::io::copy(&mut file, &mut stream).await?;
    }
    Ok(())
}
