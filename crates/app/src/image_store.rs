use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use iced::Task;
use iced::widget::image;
use openvault_core::cache::{DEFAULT_CACHE_CAPACITY, ImageCache, extract_palette, vhs_asset_key};
use openvault_core::models::Movie;
use openvault_core::storage::{SessionDir, vhs_cache_dir};

use crate::message::Message;
use crate::tasks;

pub struct ImageStore {
    cache: ImageCache,
    handles: HashMap<String, image::Handle>,
    key_for_url: HashMap<String, String>,
    inflight: HashSet<String>,
}

impl ImageStore {
    pub fn new(session_dir: Option<&SessionDir>) -> Self {
        let ephemeral_dir = session_dir
            .map(|dir| dir.path().join("images"))
            .unwrap_or_else(|| std::env::temp_dir().join("open-vault-ephemeral-images"));
        let vhs_dir = vhs_cache_dir()
            .unwrap_or_else(|| PathBuf::from(".open-vault-vhs-cache"));

        Self {
            cache: ImageCache::new(ephemeral_dir, vhs_dir, DEFAULT_CACHE_CAPACITY.max(80)),
            handles: HashMap::new(),
            key_for_url: HashMap::new(),
            inflight: HashSet::new(),
        }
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
        if trimmed.is_empty() || self.handles.contains_key(trimmed) || self.inflight.contains(trimmed) {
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
            trimmed.to_string(),
            is_vhs,
            movie_id.map(str::to_string),
        ))
    }

    pub fn enqueue_movies(&mut self, movies: &[Movie], include_featured_backdrop: bool) -> Task<Message> {
        let mut batch = Vec::new();
        for (idx, movie) in movies.iter().take(40).enumerate() {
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
        bytes: Result<Vec<u8>, String>,
        is_vhs: bool,
        movie_id: Option<&str>,
    ) -> Option<([u8; 3], [u8; 3])> {
        self.inflight.remove(&url);
        let Ok(raw) = bytes else {
            return None;
        };

        let palette = if is_vhs { extract_palette(&raw) } else { None };
        let cache_key = if is_vhs && let Some(id) = movie_id {
            self.cache.insert_vhs(id, "poster", raw.clone());
            vhs_asset_key(id, "poster")
        } else {
            self.cache.insert_ephemeral(&url, raw.clone());
            url.clone()
        };

        self.register_handle(url, cache_key, raw);
        palette
    }

    pub fn promote_to_vhs(&mut self, movie_id: &str, url: &str) -> Option<([u8; 3], [u8; 3])> {
        let bytes = self.cache.get(url)?;
        let palette = extract_palette(&bytes);
        self.cache.insert_vhs(movie_id, "poster", bytes.clone());
        let key = vhs_asset_key(movie_id, "poster");
        self.register_handle(url.to_string(), key, bytes);
        palette
    }

    pub fn remove_vhs_movie(&mut self, movie_id: &str) {
        self.cache.remove_vhs_movie(movie_id);
        self.prune_handles();
    }

    fn register_handle(&mut self, url: String, cache_key: String, bytes: Vec<u8>) {
        self.key_for_url.insert(url.clone(), cache_key);
        self.handles.insert(url, image::Handle::from_bytes(bytes));
        self.prune_handles();
    }

    fn prune_handles(&mut self) {
        self.key_for_url
            .retain(|_, cache_key| self.cache.contains_in_memory(cache_key));
        self.handles
            .retain(|url, _| self.key_for_url.contains_key(url));
    }
}
