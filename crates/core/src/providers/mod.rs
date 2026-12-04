pub mod tmdb;
mod tmdb_dto;
mod tmdb_genres;
mod tmdb_parse;
pub mod yts;
mod yts_parse;

pub use tmdb::{TMDB_GENRES, TmdbClient};
pub use yts::YtsClient;

use std::time::Duration;

const DEFAULT_TIMEOUT_SECS: u64 = 10;

pub fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .user_agent("OpenVault/0.1")
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))
}

pub async fn fetch_image_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| format!("image request failed: {e}"))?;

    if !response.status().is_success() {
        return Err(format!("image request returned HTTP {}", response.status()));
    }

    response
        .bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("failed to read image bytes: {e}"))
}
