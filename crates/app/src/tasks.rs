use std::sync::Arc;
use std::time::Duration;

use iced::Task;
use openvault_core::HttpClient;
use openvault_core::cache::extract_palette;
use openvault_core::models::{Movie, SearchFilter, SubtitleTrack};
use openvault_core::providers::{TmdbClient, YtsClient, fetch_image_bytes};
use openvault_core::subtitles::batch::list_subtitles_for_imdb_with_client;
use tokio::sync::Semaphore;

use crate::message::Message;

const MISSING_TMDB_KEY_MSG: &str =
    "Configurá tu TMDB API Key en Ajustes para cargar el catálogo real.";

pub fn fetch_catalog(http: HttpClient, tmdb_key: String) -> Task<Message> {
    Task::perform(
        async move {
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            let client = TmdbClient::with_shared_client(tmdb_key, http);
            let (trending, top_rated) =
                tokio::join!(client.fetch_trending(), client.fetch_top_rated(1));
            Ok((trending?, top_rated.unwrap_or_default()))
        },
        Message::CatalogLoaded,
    )
}

pub fn search_movies_debounced(
    http: HttpClient,
    tmdb_key: String,
    filter: SearchFilter,
    debounce_ms: u64,
) -> Task<Message> {
    Task::perform(
        async move {
            if debounce_ms > 0 {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
            }
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            TmdbClient::with_shared_client(tmdb_key, http).search_movies(&filter, 1).await
        },
        Message::SearchLoaded,
    )
}

pub fn search_movies_more(
    http: HttpClient,
    tmdb_key: String,
    filter: SearchFilter,
    page: u32,
) -> Task<Message> {
    Task::perform(
        async move {
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            TmdbClient::with_shared_client(tmdb_key, http).search_movies(&filter, page).await
        },
        Message::SearchMoreLoaded,
    )
}

pub fn fetch_movie_details(
    http: HttpClient,
    tmdb_key: String,
    torrent_api_url: String,
    subtitles_api_url: String,
    tmdb_id: String,
) -> Task<Message> {
    Task::perform(
        async move {
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            let client = TmdbClient::with_shared_client(tmdb_key, http.clone());
            let mut movie: Movie = client.fetch_movie_details(&tmdb_id).await?;
            if !movie.imdb_code.trim().is_empty() && !torrent_api_url.trim().is_empty() {
                let yts = YtsClient::with_client(&torrent_api_url, http.clone());
                if let Ok(sources) = yts.fetch_sources_by_imdb(&movie.imdb_code).await {
                    movie.sources = sources;
                }
            }
            let subtitles = if !movie.imdb_code.trim().is_empty()
                && let Ok(entries) = list_subtitles_for_imdb_with_client(
                    &http,
                    &subtitles_api_url,
                    &movie.imdb_code,
                )
                .await
            {
                entries
                    .into_iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let lower = entry.download_url.to_ascii_lowercase();
                        let src = if lower.contains("strem.io") || lower.contains("opensubtitles") {
                            "OpenSubtitles"
                        } else {
                            "YIFY"
                        };
                        SubtitleTrack {
                            id: entry.id,
                            language: entry.language,
                            source: src.to_string(),
                            active: idx == 0,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            Ok((movie, subtitles))
        },
        Message::MovieDetailsLoaded,
    )
}

pub fn fetch_image(
    http: HttpClient,
    semaphore: Arc<Semaphore>,
    catalog_host: Option<String>,
    url: String,
    is_vhs: bool,
    movie_id: Option<String>,
) -> Task<Message> {
    let target_url = url.clone();
    Task::perform(
        async move {
            let _permit = semaphore
                .acquire_owned()
                .await
                .map_err(|e| format!("image semaphore closed: {e}"))?;
            let host_slice: Vec<&str> = catalog_host.as_deref().into_iter().collect();
            let bytes = fetch_image_bytes(&http, &target_url, &host_slice).await?;
            let for_palette = bytes.clone();
            let palette = tokio::task::spawn_blocking(move || extract_palette(&for_palette))
                .await
                .ok()
                .flatten();
            Ok((bytes, palette))
        },
        move |result| Message::ImageLoaded { url, result, is_vhs, movie_id },
    )
}

pub fn test_connections(
    http: HttpClient,
    tmdb_key: String,
    stream_provider_url: String,
) -> Task<Message> {
    Task::perform(
        async move {
            let tmdb_status = if tmdb_key.trim().is_empty() {
                "TMDB sin API key configurada".to_string()
            } else {
                match TmdbClient::with_shared_client(tmdb_key, http.clone()).test_connection().await
                {
                    Ok(()) => "TMDB OK".to_string(),
                    Err(e) => format!("TMDB error: {e}"),
                }
            };

            let provider_url = stream_provider_url.trim();
            if provider_url.is_empty() {
                return tmdb_status;
            }
            let stream_status = match http.get(provider_url).send().await {
                Ok(resp) if resp.status().is_success() => "Proveedor de streams OK".to_string(),
                Ok(resp) => format!("Proveedor de streams HTTP {}", resp.status()),
                Err(e) => format!("Proveedor de streams error: {e}"),
            };
            format!("{tmdb_status} · {stream_status}")
        },
        Message::ConnectionsTested,
    )
}
