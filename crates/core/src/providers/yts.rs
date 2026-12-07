use crate::models::{Movie, SearchFilter, SortOrder, TorrentSource};
use crate::providers::{build_http_client, validate_https_public_url, validate_imdb_code};
pub use crate::providers::yts_parse::{parse_movies_response, parse_sources_for_imdb};

#[derive(Debug, Clone)]
pub struct YtsClient {
    base_url: String,
    client: reqwest::Client,
}

impl YtsClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self, String> {
        let raw = base_url.into();
        validate_https_public_url(&raw)?;
        Ok(Self::with_client(raw, build_http_client()?))
    }

    pub fn new_checked(base_url: &str, client: reqwest::Client) -> Result<Self, String> {
        validate_https_public_url(base_url)?;
        Ok(Self::with_client(base_url, client))
    }

    pub fn with_client(base_url: impl Into<String>, client: reqwest::Client) -> Self {
        Self {
            base_url: base_url.into().trim().trim_end_matches('/').to_string(),
            client,
        }
    }

    pub async fn fetch_movies(&self, filter: &SearchFilter, page: u32) -> Result<Vec<Movie>, String> {
        let url = format!("{}/list_movies.json", self.base_url);
        let mut params = vec![
            ("limit", "20".to_string()),
            ("page", page.max(1).to_string()),
            ("sort_by", map_sort_order(filter.sort).to_string()),
        ];

        if !filter.query.trim().is_empty() {
            params.push(("query_term", filter.query.trim().to_string()));
        }
        if let Some(genre) = filter.genre.as_deref().filter(|g| !g.trim().is_empty()) {
            params.push(("genre", genre.to_string()));
        }
        if let Some(quality) = filter.quality.as_deref().filter(|q| !q.trim().is_empty()) {
            params.push(("quality", quality.to_string()));
        }

        let resp = self
            .client
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("YTS request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("YTS returned HTTP {}", resp.status()));
        }

        let body = resp.text().await.map_err(|e| format!("failed to read YTS body: {e}"))?;
        parse_movies_response(&body)
    }

    pub async fn fetch_sources_by_imdb(&self, imdb_code: &str) -> Result<Vec<TorrentSource>, String> {
        if imdb_code.trim().is_empty() {
            return Ok(Vec::new());
        }
        let code = validate_imdb_code(imdb_code)?;
        let url = format!("{}/list_movies.json", self.base_url);
        let resp = self
            .client
            .get(&url)
            .query(&[("query_term", code), ("limit", "1")])
            .send()
            .await
            .map_err(|e| format!("YTS request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("YTS returned HTTP {}", resp.status()));
        }

        let body = resp.text().await.map_err(|e| format!("failed to read YTS body: {e}"))?;
        parse_sources_for_imdb(&body, code)
    }
}

fn map_sort_order(sort: SortOrder) -> &'static str {
    match sort {
        SortOrder::Seeds => "seeds",
        SortOrder::Rating => "rating",
        SortOrder::Year => "year",
        SortOrder::Title => "title",
    }
}
