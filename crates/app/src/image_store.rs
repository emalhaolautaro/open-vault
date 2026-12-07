use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use bytes::Bytes;
use iced::Task;
use iced::widget::image;
use openvault_core::HttpClient;
use openvault_core::cache::{DEFAULT_CACHE_CAPACITY, ImageCache, vhs_asset_key};
use openvault_core::models::Movie;
use openvault_core::providers::extract_host;
use openvault_core::storage::vhs_cache_dir;
use tokio::sync::Semaphore;

use crate::message::{LoadedImage, Message, PalettePair};
use crate::tasks;

const MAX_CONCURRENT_IMAGE_FETCHES: usize = 10;

pub struct ImageStore {
    cache: ImageCache,
    handles: HashMap<String, image::Handle>,
    palettes: HashMap<String, PalettePair>,
    key_for_url: HashMap<String, String>,
    inflight: HashSet<String>,
    semaphore: Arc<Semaphore>,
    http: HttpClient,
    catalog_host: Option<String>,
}

impl ImageStore {
    pub fn new(http: HttpClient, catalog_api_url: &str) -> Self {
        let vhs_dir = vhs_cache_dir().unwrap_or_else(|| PathBuf::from(".open-vault-vhs-cache"));
        Self {
            cache: ImageCache::with_vhs_dir(vhs_dir, DEFAULT_CACHE_CAPACITY.max(80)),
            handles: HashMap::new(),
            palettes: HashMap::new(),
            key_for_url: HashMap::new(),
            inflight: HashSet::new(),
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_IMAGE_FETCHES)),
            http,
            catalog_host: extract_host(catalog_api_url),
        }
    }

    pub fn set_catalog_url(&mut self, catalog_api_url: &str) {
        self.catalog_host = extract_host(catalog_api_url);
    }

    pub fn handle_for(&self, url: Option<&str>) -> Option<image::Handle> {
        url.and_then(|u| self.handles.get(u).cloned())
    }

    pub fn is_inflight(&self, url: Option<&str>) -> bool {
        url.map(str::trim).is_some_and(|u| !u.is_empty() && self.inflight.contains(u))
    }

    pub fn request_url(
        &mut self,
        url: &str,
        is_vhs: bool,
        movie_id: Option<&str>,
    ) -> Option<Task<Message>> {
        let trimmed = url.trim();
        if trimmed.is_empty()
            || self.handles.contains_key(trimmed)
            || self.inflight.contains(trimmed)
        {
            return None;
        }

        let cache_key = if is_vhs && let Some(id) = movie_id {
            vhs_asset_key(id, "poster")
        } else {
            trimmed.to_string()
        };

        if let Some(bytes) = self.cache.get(&cache_key) {
            self.register_handle(trimmed.to_string(), cache_key, bytes);
            return None;
        }

        self.inflight.insert(trimmed.to_string());
        Some(tasks::fetch_image(
            self.http.clone(),
            Arc::clone(&self.semaphore),
            self.catalog_host.clone(),
            trimmed.to_string(),
            is_vhs,
            movie_id.map(str::to_string),
        ))
    }

    pub fn enqueue_movies<'a>(
        &mut self,
        movies: impl IntoIterator<Item = &'a Movie>,
        include_featured_backdrop: bool,
    ) -> Task<Message> {
        let mut batch = Vec::new();
        for (idx, movie) in movies.into_iter().take(40).enumerate() {
            if let Some(poster) = movie.poster_url.as_deref()
                && let Some(task) = self.request_url(poster, false, Some(&movie.id))
            {
                batch.push(task);
            }
            if include_featured_backdrop
                && idx == 0
                && let Some(backdrop) = movie.backdrop_url.as_deref()
                && let Some(task) = self.request_url(backdrop, false, Some(&movie.id))
            {
                batch.push(task);
            }
        }
        Task::batch(batch)
    }

    pub fn enqueue_vhs_favorites(&mut self, favorites: &[Movie]) -> Task<Message> {
        let mut batch = Vec::new();
        for movie in favorites {
            if let Some(poster) = movie.poster_url.as_deref()
                && let Some(task) = self.request_url(poster, true, Some(&movie.id))
            {
                batch.push(task);
            }
        }
        Task::batch(batch)
    }

    pub fn on_loaded(
        &mut self,
        url: String,
        result: Result<LoadedImage, String>,
        is_vhs: bool,
        movie_id: Option<&str>,
    ) -> Option<PalettePair> {
        self.inflight.remove(&url);
        let Ok((bytes, palette)) = result else {
            return None;
        };
        if let Some(pal) = palette {
            self.palettes.insert(url.clone(), pal);
        }

        let (cache_key, handle_bytes) = if is_vhs && let Some(id) = movie_id {
            let stored = self.cache.insert_vhs(id, "poster", bytes);
            (vhs_asset_key(id, "poster"), stored)
        } else {
            self.cache.insert_ephemeral(&url, bytes.clone());
            (url.clone(), bytes)
        };

        self.register_handle(url, cache_key, handle_bytes);
        palette
    }

    pub fn promote_to_vhs(&mut self, movie_id: &str, url: &str) -> Option<PalettePair> {
        let bytes = self.cache.get(url)?;
        let palette = self.palettes.get(url).copied();
        let stored = self.cache.insert_vhs(movie_id, "poster", bytes);
        let key = vhs_asset_key(movie_id, "poster");
        self.register_handle(url.to_string(), key, stored);
        palette
    }

    pub fn remove_vhs_movie(&mut self, movie_id: &str) {
        self.cache.remove_vhs_movie(movie_id);
        self.prune_handles();
    }

    fn register_handle(&mut self, url: String, cache_key: String, bytes: Bytes) {
        self.key_for_url.insert(url.clone(), cache_key);
        self.handles.insert(url, image::Handle::from_bytes(bytes));
        self.prune_handles();
    }

    fn prune_handles(&mut self) {
        self.key_for_url.retain(|_, cache_key| self.cache.contains_in_memory(cache_key));
        self.handles.retain(|url, _| self.key_for_url.contains_key(url));
        self.palettes.retain(|url, _| self.key_for_url.contains_key(url));
    }
}
