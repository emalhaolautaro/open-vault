use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt, AsyncWriteExt, SeekFrom};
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
        let total_len = tokio::fs::metadata(&path)
            .await
            .map_err(|e| format!("Failed to stat file for streaming: {e}"))?
            .len();
        let content_type = content_type_for(&path);
        Self::serve_stream_factory(total_len, content_type, move || {
            let p = path.clone();
            async move { File::open(&p).await.map_err(|e| format!("Failed to open file: {e}")) }
        })
        .await
    }

    pub async fn serve_stream_factory<F, Fut, R>(
        total_len: u64,
        content_type: &'static str,
        make_reader: F,
    ) -> Result<Self, String>
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<R, String>> + Send + 'static,
        R: AsyncRead + AsyncSeek + Unpin + Send + 'static,
    {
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
        let factory = Arc::new(make_reader);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        if let Ok((stream, _)) = accepted {
                            let expected = token.clone();
                            let factory = Arc::clone(&factory);
                            tokio::spawn(async move {
                                let _ = handle_connection(
                                    stream, &expected, total_len, content_type, &*factory,
                                ).await;
                            });
                        }
                    }
                }
            }
        });

        Ok(Self { url, shutdown: Some(tx) })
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

async fn write_error(stream: &mut TcpStream, status: &str, extra: &str) {
    let resp = format!("HTTP/1.1 {status}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(resp.as_bytes()).await;
}

async fn read_request_head(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 512];
    while buf.len() < MAX_HEADER_BYTES {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

async fn handle_connection<F, Fut, R>(
    mut stream: TcpStream,
    expected_token: &str,
    total_len: u64,
    content_type: &'static str,
    make_reader: &F,
) -> std::io::Result<()>
where
    F: Fn() -> Fut + Send + Sync,
    Fut: Future<Output = Result<R, String>> + Send,
    R: AsyncRead + AsyncSeek + Unpin + Send,
{
    let Some(req) = read_request_head(&mut stream).await? else { return Ok(()) };
    let mut lines = req.lines();
    let Some((method, path)) = lines.next().and_then(|l| {
        let mut p = l.split_whitespace();
        Some((p.next()?, p.next()?))
    }) else {
        write_error(&mut stream, "400 Bad Request", "").await;
        return Ok(());
    };

    let is_head = method == "HEAD";
    if method != "GET" && !is_head {
        write_error(&mut stream, "405 Method Not Allowed", "").await;
        return Ok(());
    }
    if path != format!("/{expected_token}/stream") {
        let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let status = if segs.len() == 2 && segs[1] == "stream" { "403 Forbidden" } else { "404 Not Found" };
        write_error(&mut stream, status, "").await;
        return Ok(());
    }

    let range_hdr = lines.find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim().eq_ignore_ascii_case("range").then(|| v.trim())
    });

    let (status, range_line, start, len) = match range_hdr {
        Some(raw) => match parse_byte_range(raw, total_len) {
            Ok((s, e)) => ("206 Partial Content", format!("Content-Range: bytes {s}-{e}/{total_len}\r\n"), s, e - s + 1),
            Err(RangeError::Unsatisfiable) => {
                write_error(&mut stream, "416 Range Not Satisfiable", &format!("Content-Range: bytes */{total_len}\r\n")).await;
                return Ok(());
            }
            Err(RangeError::InvalidSyntax) => {
                write_error(&mut stream, "400 Bad Request", "").await;
                return Ok(());
            }
        },
        None => ("200 OK", String::new(), 0, total_len),
    };

    let hdr = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\n{range_line}Content-Length: {len}\r\nConnection: close\r\n\r\n"
    );
    if is_head {
        stream.write_all(hdr.as_bytes()).await?;
        return Ok(());
    }
    let Ok(mut reader) = make_reader().await else {
        write_error(&mut stream, "503 Service Unavailable", "").await;
        return Ok(());
    };
    if start > 0 {
        reader.seek(SeekFrom::Start(start)).await?;
    }
    stream.write_all(hdr.as_bytes()).await?;
    tokio::io::copy(&mut reader.take(len), &mut stream).await?;
    Ok(())
}
