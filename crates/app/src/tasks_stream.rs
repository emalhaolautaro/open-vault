use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use iced::Task;
use openvault_core::HttpClient;
use openvault_core::models::{Movie, TorrentSource};
use openvault_core::player::find_local_subtitles;
use openvault_core::providers::{TmdbClient, YtsClient};
use openvault_core::storage::ephemeral_streams_dir;
use openvault_core::subtitles::batch::download_stream_subtitles_with_client;
use openvault_core::torrent::{
    EphemeralStream, TorrentEngine, sanitize_movie_id, start_ephemeral_stream,
};
use tokio::sync::Mutex;

use crate::message::Message;

#[derive(Clone)]
pub struct StreamStartedPayload {
    pub movie_id: String,
    pub title: String,
    pub quality: String,
    pub stream: Arc<Mutex<Option<EphemeralStream>>>,
    pub subtitle_paths: Vec<PathBuf>,
    pub url: String,
    pub auth_token: Option<String>,
    pub start_secs: u64,
}

impl fmt::Debug for StreamStartedPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamStartedPayload")
            .field("movie_id", &self.movie_id)
            .field("title", &self.title)
            .field("quality", &self.quality)
            .field("subtitle_paths", &self.subtitle_paths)
            .field("url", &self.url)
            .field("start_secs", &self.start_secs)
            .finish_non_exhaustive()
    }
}

pub struct StreamRequest {
    pub http: HttpClient,
    pub engine: Option<Arc<TorrentEngine>>,
    pub session_path: PathBuf,
    pub tmdb_api_key: String,
    pub torrent_api_url: String,
    pub subtitles_api_url: String,
    pub movie: Movie,
    pub preferred_source: Option<TorrentSource>,
    pub start_secs: u64,
}

pub fn start_instant_stream(req: StreamRequest) -> Task<Message> {
    Task::perform(
        async move {
            let mut movie = req.movie;
            let source = match req.preferred_source {
                Some(src) => src,
                None => {
                    resolve_best_source(
                        &req.http,
                        &mut movie,
                        &req.tmdb_api_key,
                        &req.torrent_api_url,
                    )
                    .await?
                }
            };
            let engine = match req.engine {
                Some(shared) => shared,
                None => {
                    let base = ephemeral_streams_dir()
                        .unwrap_or_else(|| req.session_path.join("streams"));
                    Arc::new(TorrentEngine::new(base).await?)
                }
            };
            let stream =
                start_ephemeral_stream(engine, &movie.id, &source.info_hash, &movie.title).await?;

            let safe_id = sanitize_movie_id(&movie.id).unwrap_or_else(|_| "movie".to_string());
            let subs_dir = req.session_path.join("subs").join(&safe_id);
            if !movie.imdb_code.trim().is_empty() {
                let _ = download_stream_subtitles_with_client(
                    &req.http,
                    &req.subtitles_api_url,
                    &movie.imdb_code,
                    stream.video_hash(),
                    Some(stream.total_bytes()),
                    Some(stream.file_name()),
                    &subs_dir,
                )
                .await;
            }
            let subtitle_paths = find_local_subtitles(&subs_dir.join("stream.mkv"));
            let url = stream.url().to_string();
            let auth_token = stream.auth_token().map(str::to_string);

            Ok(StreamStartedPayload {
                movie_id: movie.id,
                title: movie.title,
                quality: source.quality,
                stream: Arc::new(Mutex::new(Some(stream))),
                subtitle_paths,
                url,
                auth_token,
                start_secs: req.start_secs,
            })
        },
        Message::StreamReady,
    )
}

async fn resolve_best_source(
    http: &HttpClient,
    movie: &mut Movie,
    tmdb_key: &str,
    torrent_api_url: &str,
) -> Result<TorrentSource, String> {
    if movie.imdb_code.trim().is_empty() && !tmdb_key.trim().is_empty() {
        let client = TmdbClient::with_shared_client(tmdb_key, http.clone());
        if let Ok(details) = client.fetch_movie_details(&movie.id).await {
            movie.imdb_code = details.imdb_code;
        }
    }
    if movie.imdb_code.trim().is_empty() {
        return Err("No se encontró IMDb ID para buscar fuentes torrent.".to_string());
    }
    if torrent_api_url.trim().is_empty() {
        return Err("Configurá la URL del proveedor torrent en Ajustes.".to_string());
    }
    let sources = YtsClient::with_client(torrent_api_url, http.clone())
        .fetch_sources_by_imdb(&movie.imdb_code)
        .await?;
    sources
        .iter()
        .find(|s| s.quality.contains("1080"))
        .or_else(|| sources.first())
        .cloned()
        .ok_or_else(|| "No hay fuentes torrent disponibles para esta película.".to_string())
}

pub fn stop_ephemeral_stream(stream: Arc<Mutex<Option<EphemeralStream>>>) -> Task<Message> {
    Task::perform(
        async move {
            let taken = stream.lock().await.take();
            if let Some(active) = taken {
                active.stop().await;
            }
        },
        |()| Message::StreamStopped,
    )
}

pub fn spawn_fallback_player(path: &Path) -> Result<(), String> {
    if Command::new("vlc").arg("--").arg(path).spawn().is_ok() {
        return Ok(());
    }
    opener::open(path).map_err(|e| format!("failed to open media file: {e}"))
}
