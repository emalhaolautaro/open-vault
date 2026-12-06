use std::path::Path;
use std::time::Duration;

use crate::subtitles::compute_opensubtitles_hash_async;
use crate::torrent::engine::{TorrentEngine, TorrentStatsSnapshot};
use crate::torrent::range::content_type_for;
use crate::torrent::server::LocalStreamServer;

/// Active ephemeral torrent stream backed by a local authenticated HTTP Range server.
pub struct EphemeralStream {
    url: String,
    torrent_id: usize,
    file_name: String,
    total_bytes: u64,
    video_hash: Option<String>,
    engine: TorrentEngine,
    _server: LocalStreamServer,
}

impl EphemeralStream {
    pub fn url(&self) -> &str {
        &self.url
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

    pub async fn stop(self) {
        drop(self._server);
        let _ = self.engine.delete_torrent(self.torrent_id, true).await;
    }
}

/// Starts an ephemeral `librqbit` session and exposes its largest allowed video file over
/// loopback HTTP Range streaming without waiting for the full download to finish.
pub async fn start_ephemeral_stream(
    session_dir: &Path,
    movie_id: &str,
    info_hash: &str,
    title: &str,
) -> Result<EphemeralStream, String> {
    let engine = TorrentEngine::new(session_dir.join("stream")).await?;
    let active = engine.add_magnet(movie_id, info_hash, title).await?;
    let handle = engine.get_handle(active.id)?;
    let file_idx = active.video_file_idx;
    let total_bytes = active.total_bytes;
    let content_type = content_type_for(Path::new(&active.video_file_name));

    let hash_handle = handle.clone();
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

    let server = LocalStreamServer::serve_stream_factory(
        total_bytes,
        content_type,
        move || {
            let h = handle.clone();
            async move {
                h.stream(file_idx)
                    .await
                    .map_err(|e| format!("Failed to open torrent stream: {e}"))
            }
        },
    )
    .await?;

    let url = server.url().to_string();
    Ok(EphemeralStream {
        url,
        torrent_id: active.id,
        file_name: active.video_file_name,
        total_bytes,
        video_hash,
        engine,
        _server: server,
    })
}
