use std::collections::HashMap;

use openvault_core::models::Movie;

/// Normalized single-source-of-truth movie entity repository indexed by movie ID.
#[derive(Default)]
pub struct MovieStore {
    entities: HashMap<String, Movie>,
    trending_ids: Vec<String>,
    top_rated_ids: Vec<String>,
    search_ids: Vec<String>,
}

impl MovieStore {
    pub fn get(&self, id: &str) -> Option<&Movie> {
        self.entities.get(id)
    }

    pub fn featured(&self) -> Option<&Movie> {
        self.trending_ids.first().and_then(|id| self.entities.get(id))
    }

    pub fn trending(&self) -> impl Iterator<Item = &Movie> {
        self.trending_ids.iter().filter_map(|id| self.entities.get(id))
    }

    pub fn is_trending_empty(&self) -> bool {
        self.trending_ids.is_empty()
    }

    pub fn top_rated(&self) -> impl Iterator<Item = &Movie> {
        self.top_rated_ids.iter().filter_map(|id| self.entities.get(id))
    }

    pub fn is_top_rated_empty(&self) -> bool {
        self.top_rated_ids.is_empty()
    }

    pub fn search_results(&self) -> impl Iterator<Item = &Movie> {
        self.search_ids.iter().filter_map(|id| self.entities.get(id))
    }

    pub fn search_len(&self) -> usize {
        self.search_ids.len()
    }

    pub fn by_ids<'a>(&'a self, ids: &'a [String]) -> impl Iterator<Item = &'a Movie> {
        ids.iter().filter_map(|id| self.entities.get(id))
    }

    pub fn apply_palette(&mut self, id: &str, primary: [u8; 3], accent: [u8; 3]) {
        if let Some(movie) = self.entities.get_mut(id) {
            movie.primary_rgb = primary;
            movie.accent_rgb = accent;
        }
    }

    pub fn set_catalog(&mut self, trending: Vec<Movie>, top_rated: Vec<Movie>, sync_search: bool) {
        self.trending_ids = self.ingest(trending);
        self.top_rated_ids = self.ingest(top_rated);
        if sync_search {
            self.search_ids = self.trending_ids.clone();
        }
    }

    pub fn set_search(&mut self, results: Vec<Movie>) {
        self.search_ids = self.ingest(results);
    }

    pub fn append_search(&mut self, results: Vec<Movie>) -> Vec<String> {
        let incoming = self.ingest(results);
        let mut added = Vec::new();
        for id in incoming {
            if !self.search_ids.contains(&id) {
                added.push(id.clone());
                self.search_ids.push(id);
            }
        }
        added
    }

    pub fn upsert(&mut self, src: Movie) {
        if let Some(dst) = self.entities.get_mut(&src.id) {
            if !src.imdb_code.is_empty() { dst.imdb_code = src.imdb_code; }
            if src.runtime_mins > 0 { dst.runtime_mins = src.runtime_mins; }
            if !src.director.is_empty() { dst.director = src.director; }
            if !src.genres.is_empty() { dst.genres = src.genres; }
            if !src.synopsis.is_empty() { dst.synopsis = src.synopsis; }
            if src.poster_url.is_some() { dst.poster_url = src.poster_url; }
            if src.backdrop_url.is_some() { dst.backdrop_url = src.backdrop_url; }
            if !src.sources.is_empty() { dst.sources = src.sources; }
        } else {
            self.entities.insert(src.id.clone(), src);
        }
    }

    fn ingest(&mut self, movies: Vec<Movie>) -> Vec<String> {
        let mut ids = Vec::with_capacity(movies.len());
        for m in movies {
            ids.push(m.id.clone());
            self.upsert(m);
        }
        ids
    }
}
