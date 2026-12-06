use iced::Task;
use openvault_core::models::{SearchFilter, SubtitleTrack};
use openvault_core::providers::{TmdbClient, YtsClient, build_http_client, fetch_image_bytes};
use openvault_core::subtitles::list_subtitles_for_imdb;

use crate::message::Message;

const MISSING_TMDB_KEY_MSG: &str =
    "Configurá tu TMDB API Key en Ajustes para cargar el catálogo real.";

pub fn fetch_catalog(tmdb_key: String) -> Task<Message> {
    Task::perform(
        async move {
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            let client = TmdbClient::new(tmdb_key)?;
            let trending = client.fetch_trending().await?;
            let top_rated = client.fetch_top_rated(1).await.unwrap_or_default();
            Ok((trending, top_rated))
        },
        Message::CatalogLoaded,
    )
}

pub fn search_movies(tmdb_key: String, filter: SearchFilter) -> Task<Message> {
    search_movies_page(tmdb_key, filter, 1, Message::SearchLoaded)
}

pub fn search_movies_more(tmdb_key: String, filter: SearchFilter, page: u32) -> Task<Message> {
    search_movies_page(tmdb_key, filter, page, Message::SearchMoreLoaded)
}

fn search_movies_page(
    tmdb_key: String,
    filter: SearchFilter,
    page: u32,
    map: fn(Result<Vec<openvault_core::models::Movie>, String>) -> Message,
) -> Task<Message> {
    Task::perform(
        async move {
            if tmdb_key.trim().is_empty() {
                return Err(MISSING_TMDB_KEY_MSG.to_string());
            }
            let client = TmdbClient::new(tmdb_key)?;
            client.search_movies(&filter, page).await
        },
        map,
    )
}

pub fn fetch_movie_details(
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
            let client = TmdbClient::new(tmdb_key)?;
            let mut movie = client.fetch_movie_details(&tmdb_id).await?;
            if !movie.imdb_code.trim().is_empty() && !torrent_api_url.trim().is_empty()
                && let Ok(yts) = YtsClient::new(&torrent_api_url)
                && let Ok(sources) = yts.fetch_sources_by_imdb(&movie.imdb_code).await
            {
                movie.sources = sources;
            }
            let subtitles = if !movie.imdb_code.trim().is_empty()
                && let Ok(entries) = list_subtitles_for_imdb(&subtitles_api_url, &movie.imdb_code).await
            {
                entries
                    .into_iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let lower_url = entry.download_url.to_ascii_lowercase();
                        let source = if lower_url.contains("strem.io")
                            || lower_url.contains("opensubtitles")
                        {
                            "OpenSubtitles"
                        } else {
                            "YIFY"
                        };
                        SubtitleTrack {
                            id: entry.id,
                            language: entry.language,
                            source: source.to_string(),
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

pub fn fetch_image(url: String, is_vhs: bool, movie_id: Option<String>) -> Task<Message> {
    let target_url = url.clone();
    Task::perform(
        async move {
            let client = build_http_client()?;
            fetch_image_bytes(&client, &target_url).await
        },
        move |bytes| Message::ImageLoaded {
            url,
            bytes,
            is_vhs,
            movie_id,
        },
    )
}

pub fn test_connections(tmdb_key: String, stream_provider_url: String) -> Task<Message> {
    Task::perform(
        async move {
            let tmdb_status = if tmdb_key.trim().is_empty() {
                "TMDB sin API key configurada".to_string()
            } else {
                match TmdbClient::new(tmdb_key) {
                    Ok(tmdb) => match tmdb.test_connection().await {
                        Ok(()) => "TMDB OK".to_string(),
                        Err(e) => format!("TMDB error: {e}"),
                    },
                    Err(e) => format!("TMDB cliente error: {e}"),
                }
            };

            let provider_url = stream_provider_url.trim();
            if provider_url.is_empty() {
                return tmdb_status;
            }

            let stream_status = match build_http_client() {
                Ok(client) => match client.get(provider_url).send().await {
                    Ok(resp) if resp.status().is_success() => "Proveedor de streams OK".to_string(),
                    Ok(resp) => format!("Proveedor de streams HTTP {}", resp.status()),
                    Err(e) => format!("Proveedor de streams error: {e}"),
                },
                Err(e) => format!("Cliente HTTP error: {e}"),
            };

            format!("{tmdb_status} · {stream_status}")
        },
        Message::ConnectionsTested,
    )
}
