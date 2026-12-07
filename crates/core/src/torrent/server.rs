use std::future::Future;
use std::io::SeekFrom;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::io::ReaderStream;
use tokio_util::sync::CancellationToken;
use tower::limit::ConcurrencyLimitLayer;
use tower_http::timeout::TimeoutLayer;

use crate::torrent::range::{bearer_token, content_type_for, generate_session_token, verify_token};
pub use crate::torrent::range::{RangeError, parse_byte_range};

const MAX_CONCURRENT_STREAMS: usize = 16;
const REQUEST_HEADER_TIMEOUT: Duration = Duration::from_secs(15);
const STREAM_CHUNK_BYTES: usize = 64 * 1024;

trait AsyncReadSeek: AsyncRead + AsyncSeek {}
impl<T: AsyncRead + AsyncSeek> AsyncReadSeek for T {}

type BoxReader = Pin<Box<dyn AsyncReadSeek + Send>>;
type BoxReaderFuture = Pin<Box<dyn Future<Output = Result<BoxReader, String>> + Send>>;
type ReaderFactory = dyn Fn() -> BoxReaderFuture + Send + Sync;

struct ServerState {
    token: String,
    total_len: u64,
    content_type: &'static str,
    make_reader: Arc<ReaderFactory>,
}

/// Hardened `127.0.0.1` HTTP/1.1 Range server backed by `axum`, gated by a constant-time
/// 32-char CSPRNG hex token (via `Authorization: Bearer <token>` or `/{token}/stream`).
pub struct LocalStreamServer {
    url: String,
    stream_url: String,
    token: String,
    cancel: CancellationToken,
    task: JoinHandle<()>,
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

        let token = generate_session_token()?;
        let stream_url = format!("http://127.0.0.1:{port}/stream");
        let url = format!("http://127.0.0.1:{port}/{token}/stream");
        let make_reader: Arc<ReaderFactory> = Arc::new(move || {
            let fut = make_reader();
            Box::pin(async move { Ok(Box::pin(fut.await?) as BoxReader) })
        });
        let state = Arc::new(ServerState { token: token.clone(), total_len, content_type, make_reader });

        let app = Router::new()
            .route("/stream", get(handle_bearer_stream))
            .route("/{token}/stream", get(handle_path_stream))
            .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_HEADER_TIMEOUT))
            .layer(ConcurrencyLimitLayer::new(MAX_CONCURRENT_STREAMS))
            .with_state(state);

        let cancel = CancellationToken::new();
        let shutdown_token = cancel.clone();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(shutdown_token.cancelled_owned())
                .await;
        });

        Ok(Self { url, stream_url, token, cancel, task })
    }

    pub fn url(&self) -> &str { &self.url }
    pub fn stream_url(&self) -> &str { &self.stream_url }
    pub fn auth_token(&self) -> &str { &self.token }
}

impl Drop for LocalStreamServer {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.task.abort();
    }
}

async fn handle_bearer_stream(
    method: Method,
    headers: HeaderMap,
    State(state): State<Arc<ServerState>>,
) -> Response {
    if !verify_token(&state.token, bearer_token(&headers)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    serve_range_stream(method, &headers, &state).await
}

async fn handle_path_stream(
    method: Method,
    Path(path_token): Path<String>,
    headers: HeaderMap,
    State(state): State<Arc<ServerState>>,
) -> Response {
    if !verify_token(&state.token, Some(&path_token)) && !verify_token(&state.token, bearer_token(&headers)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    serve_range_stream(method, &headers, &state).await
}

async fn serve_range_stream(method: Method, headers: &HeaderMap, state: &ServerState) -> Response {
    let (status, content_range, start, len) = match headers.get(header::RANGE) {
        Some(raw_val) => {
            let Ok(raw) = raw_val.to_str() else { return StatusCode::BAD_REQUEST.into_response() };
            match parse_byte_range(raw, state.total_len) {
                Ok((s, e)) => (StatusCode::PARTIAL_CONTENT, Some(format!("bytes {s}-{e}/{}", state.total_len)), s, e - s + 1),
                Err(RangeError::Unsatisfiable) => {
                    return (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{}", state.total_len))]).into_response();
                }
                Err(RangeError::InvalidSyntax) => return StatusCode::BAD_REQUEST.into_response(),
            }
        }
        None => (StatusCode::OK, None, 0, state.total_len),
    };

    let body = if method == Method::HEAD || len == 0 {
        Body::empty()
    } else {
        let Ok(mut reader) = (state.make_reader)().await else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
        if start > 0 && reader.seek(SeekFrom::Start(start)).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        Body::from_stream(ReaderStream::with_capacity(reader.take(len), STREAM_CHUNK_BYTES))
    };

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, state.content_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, len.to_string());
    if let Some(cr) = content_range {
        builder = builder.header(header::CONTENT_RANGE, cr);
    }
    builder.body(body).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
