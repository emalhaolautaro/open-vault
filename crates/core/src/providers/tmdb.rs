use crate::models::{Movie, SearchFilter};
use crate::providers::{
    build_http_client, validate_https_public_url, validate_imdb_code, validate_tmdb_id,
};
pub use crate::providers::tmdb_parse::{
    TMDB_GENRES, apply_movie_details, filter_and_sort_movies, genre_id_to_name, genre_name_to_id,
    map_discover_sort, parse_find_response, parse_movie_details, parse_movie_list,
};

const TMDB_DEFAULT_BASE_URL: &str = "https://api.themoviedb.org/3";

#[derive(Debug, Clone)]
pub struct TmdbClient {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl TmdbClient {
    pub fn new(api_key: impl Into<String>) -> Result<Self, String> {
        Ok(Self::with_shared_client(api_key, build_http_client()?))
    }

    pub fn with_shared_client(api_key: impl Into<String>, client: reqwest::Client) -> Self {
        Self::with_client(api_key, TMDB_DEFAULT_BASE_URL, client)
    }

    pub fn with_client(
        api_key: impl Into<String>,
        base_url: impl Into<String>,
        client: reqwest::Client,
    ) -> Self {
        Self {
            api_key: api_key.into().trim().to_string(),
            base_url: base_url.into().trim().trim_end_matches('/').to_string(),
            client,
        }
    }

    pub fn new_checked(
        api_key: impl Into<String>,
        base_url: &str,
        client: reqwest::Client,
    ) -> Result<Self, String> {
        let clean = validate_https_public_url(base_url)?;
        Ok(Self::with_client(api_key, clean.as_str(), client))
    }

    pub async fn fetch_trending(&self) -> Result<Vec<Movie>, String> {
        self.require_key()?;
        let url = format!("{}/trending/movie/week", self.base_url);
        let body = self.get_text(&url, &[("language", "es-AR")]).await?;
        parse_movie_list(&body)
    }

    pub async fn fetch_top_rated(&self, page: u32) -> Result<Vec<Movie>, String> {
        self.require_key()?;
        let page_str = page.max(1).to_string();
        let url = format!("{}/movie/top_rated", self.base_url);
        let body =
            self.get_text(&url, &[("language", "es-AR"), ("page", page_str.as_str())]).await?;
        parse_movie_list(&body)
    }

    pub async fn search_movies(
        &self,
        filter: &SearchFilter,
        page: u32,
    ) -> Result<Vec<Movie>, String> {
        self.require_key()?;
        let page_str = page.max(1).to_string();
        let query_text = filter.query.trim();

        if !query_text.is_empty() {
            let url = format!("{}/search/movie", self.base_url);
            let body = self
                .get_text(
                    &url,
                    &[("language", "es-AR"), ("query", query_text), ("page", &page_str)],
                )
                .await?;
            let movies = parse_movie_list(&body)?;
            return Ok(filter_and_sort_movies(movies, filter));
        }

        let url = format!("{}/discover/movie", self.base_url);
        let sort_by = map_discover_sort(filter.sort);
        let genre_id = filter.genre.as_deref().and_then(genre_name_to_id).map(|id| id.to_string());
        let mut params = vec![
            ("language", "es-AR"),
            ("page", page_str.as_str()),
            ("sort_by", sort_by),
        ];
        if let Some(id) = genre_id.as_deref() {
            params.push(("with_genres", id));
        }

        let body = self.get_text(&url, &params).await?;
        parse_movie_list(&body)
    }

    pub async fn fetch_movie_details(&self, tmdb_id: &str) -> Result<Movie, String> {
        self.require_key()?;
        let id = validate_tmdb_id(tmdb_id)?;
        let url = format!("{}/movie/{id}", self.base_url);
        let body = self
            .get_text(&url, &[("language", "es-AR"), ("append_to_response", "credits,external_ids")])
            .await?;
        parse_movie_details(&body)
    }

    pub async fn test_connection(&self) -> Result<(), String> {
        self.require_key()?;
        let url = format!("{}/configuration", self.base_url);
        let _ = self.get_text(&url, &[]).await?;
        Ok(())
    }

    pub async fn enrich_movie(&self, movie: &mut Movie) -> Result<(), String> {
        self.require_key()?;
        let imdb = validate_imdb_code(&movie.imdb_code)?;
        let find_url = format!("{}/find/{imdb}", self.base_url);
        let find_body = self
            .get_text(&find_url, &[("external_source", "imdb_id"), ("language", "es-AR")])
            .await?;

        let Some(tmdb_id) = parse_find_response(&find_body)? else {
            return Ok(());
        };
        let id_str = tmdb_id.to_string();
        let valid_id = validate_tmdb_id(&id_str)?;
        let detail_url = format!("{}/movie/{valid_id}", self.base_url);
        let detail_body = self
            .get_text(
                &detail_url,
                &[
                    ("language", "es-AR"),
                    ("append_to_response", "images"),
                    ("include_image_language", "es,en,null"),
                ],
            )
            .await?;

        apply_movie_details(movie, &detail_body)
    }

    fn require_key(&self) -> Result<(), String> {
        if self.api_key.is_empty() {
            return Err("TMDB API key is empty".to_string());
        }
        Ok(())
    }

    async fn get_text(&self, url: &str, params: &[(&str, &str)]) -> Result<String, String> {
        let mut query = params.to_vec();
        query.push(("api_key", self.api_key.as_str()));
        let resp = self
            .client
            .get(url)
            .query(&query)
            .send()
            .await
            .map_err(|e| format!("TMDB request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("TMDB returned HTTP {}", resp.status()));
        }
        resp.text().await.map_err(|e| format!("failed to read TMDB body: {e}"))
    }
}
