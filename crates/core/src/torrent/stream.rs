use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::storage::ephemeral_streams_dir;
use crate::subtitles::compute_opensubtitles_hash_async;
use crate::torrent::engine::{TorrentEngine, TorrentStatsSnapshot};
use crate::torrent::range::content_type_for;
use crate::torrent::server::LocalStreamServer;

/// Active ephemeral torrent stream backed by a shared `TorrentEngine`, real-disk cache dir,
/// and a local Bearer-authenticated HTTP Range server.
pub struct EphemeralStream {
    url: String,
    auth_token: String,
    torrent_id: usize,
    file_name: String,
    total_bytes: u64,
    video_hash: Option<String>,
    stream_dir: Option<tempfile::TempDir>,
    engine: Arc<TorrentEngine>,
    server: Option<LocalStreamServer>,
}

impl EphemeralStream {
    /// Returns the tokenless loopback URL (`http://127.0.0.1:{port}/stream`) meant to be paired
    /// with `Authorization: Bearer <auth_token>` over IPC.
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn auth_token(&self) -> Option<&str> {
        Some(&self.auth_token)
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn video_name(&self) -> &str {
        &self.file_name
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn video_hash(&self) -> Option<&str> {
        self.video_hash.as_deref()
    }

    pub fn stats(&self) -> Option<TorrentStatsSnapshot> {
        self.engine.stats(self.torrent_id)
    }

    pub async fn stop(mut self) {
        drop(self.server.take());
        let _ = self.engine.delete_torrent(self.torrent_id, true).await;
        drop(self.stream_dir.take());
    }
}

impl Drop for EphemeralStream {
    fn drop(&mut self) {
        drop(self.server.take());
        if let Some(dir) = self.stream_dir.take() {
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                let engine = Arc::clone(&self.engine);
                let id = self.torrent_id;
                rt.spawn(async move {
                    let _ = engine.delete_torrent(id, true).await;
                    drop(dir);
                });
            } else {
                drop(dir);
            }
        }
    }
}

fn create_stream_cache_dir() -> Result<tempfile::TempDir, String> {
    let base = ephemeral_streams_dir()
        .ok_or_else(|| "No local cache directory available for ephemeral streams".to_string())?;
    std::fs::create_dir_all(&base)
        .map_err(|e| format!("Failed to create ephemeral streams cache dir: {e}"))?;

    let mut builder = tempfile::Builder::new();
    builder.prefix("stream-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder
        .tempdir_in(&base)
        .map_err(|e| format!("Failed to create per-stream cache tempdir: {e}"))
}

/// Starts an ephemeral stream on the shared `TorrentEngine` inside `dirs::cache_dir()/open-vault/streams`
/// (never `/tmp` `tmpfs`) and exposes its video file over loopback HTTP Range streaming.
pub async fn start_ephemeral_stream(
    engine: Arc<TorrentEngine>,
    movie_id: &str,
    info_hash: &str,
    title: &str,
) -> Result<EphemeralStream, String> {
    let stream_dir = create_stream_cache_dir()?;
    let active = engine
        .add_magnet_to_dir(movie_id, info_hash, title, stream_dir.path(), false)
        .await?;

    let handle = match engine.get_handle(active.id) {
        Ok(h) => h,
        Err(e) => {
            let _ = engine.delete_torrent(active.id, true).await;
            return Err(e);
        }
    };
    let file_idx = active.video_file_idx;
    let total_bytes = active.total_bytes;
    let content_type = content_type_for(Path::new(&active.video_file_name));

    let hash_handle = Arc::clone(&handle);
    let video_hash = tokio::time::timeout(Duration::from_secs(8), async move {
        let mut s = hash_handle
            .stream(file_idx)
            .await
            .map_err(|e| format!("Failed to open torrent stream for hashing: {e}"))?;
        compute_opensubtitles_hash_async(&mut s, total_bytes).await
    })
    .await
    .ok()
    .and_then(Result::ok);

    let server = match LocalStreamServer::serve_stream_factory(total_bytes, content_type, move || {
        let h = Arc::clone(&handle);
        async move {
            h.stream(file_idx)
                .await
                .map_err(|e| format!("Failed to open torrent stream: {e}"))
        }
    })
    .await
    {
        Ok(s) => s,
        Err(e) => {
            let _ = engine.delete_torrent(active.id, true).await;
            return Err(e);
        }
    };

    let url = server.stream_url().to_string();
    let auth_token = server.auth_token().to_string();
    Ok(EphemeralStream {
        url,
        auth_token,
        torrent_id: active.id,
        file_name: active.video_file_name,
        total_bytes,
        video_hash,
        stream_dir: Some(stream_dir),
        engine,
        server: Some(server),
    })
}
