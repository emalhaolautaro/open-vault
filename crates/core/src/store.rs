use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cache::remove_vhs_files;
use crate::models::{Movie, WatchProgress};
use crate::ports::LibraryStore;
use crate::storage::{app_config_dir, atomic_write, vhs_cache_dir};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LibrarySnapshot {
    #[serde(default)]
    favorites: Vec<Movie>,
    #[serde(default)]
    continue_watching: Vec<WatchProgress>,
}

pub struct JsonLibraryStore {
    path: PathBuf,
    vhs_dir: Option<PathBuf>,
    data: LibrarySnapshot,
    dirty: bool,
}

impl JsonLibraryStore {
    pub fn new() -> Result<Self, String> {
        let dir = app_config_dir().ok_or_else(|| "No config directory found".to_string())?;
        let path = dir.join("library.json");
        let vhs_dir = vhs_cache_dir();
        Ok(Self::load_internal(path, vhs_dir))
    }

    pub fn new_at(path: PathBuf) -> Self {
        let vhs_dir = path.parent().map(|p| p.join("vhs-cache"));
        Self::load_internal(path, vhs_dir)
    }

    pub fn with_vhs_dir(path: PathBuf, vhs_dir: PathBuf) -> Self {
        Self::load_internal(path, Some(vhs_dir))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn load_internal(path: PathBuf, vhs_dir: Option<PathBuf>) -> Self {
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        Self { path, vhs_dir, data, dirty: false }
    }

    fn persist(&mut self) {
        if let Ok(json) = serde_json::to_vec_pretty(&self.data)
            && atomic_write(&self.path, &json, false).is_ok()
        {
            self.dirty = false;
        }
    }
}

impl Drop for JsonLibraryStore {
    fn drop(&mut self) {
        if self.dirty {
            self.persist();
        }
    }
}

impl LibraryStore for JsonLibraryStore {
    fn favorites(&self) -> &[Movie] {
        &self.data.favorites
    }

    fn is_favorite(&self, movie_id: &str) -> bool {
        self.data.favorites.iter().any(|m| m.id == movie_id)
    }

    fn toggle_favorite(&mut self, movie: Movie) -> bool {
        if let Some(pos) = self.data.favorites.iter().position(|m| m.id == movie.id) {
            let removed = self.data.favorites.remove(pos);
            if let Some(vhs_dir) = &self.vhs_dir {
                remove_vhs_files(vhs_dir, &removed.id);
            }
            self.persist();
            false
        } else {
            self.data.favorites.push(movie);
            self.persist();
            true
        }
    }

    fn update_favorite_palette(&mut self, movie_id: &str, primary_rgb: [u8; 3], accent_rgb: [u8; 3]) {
        if let Some(movie) = self.data.favorites.iter_mut().find(|m| m.id == movie_id) {
            movie.primary_rgb = primary_rgb;
            movie.accent_rgb = accent_rgb;
            self.persist();
        }
    }

    fn continue_watching(&self) -> &[WatchProgress] {
        &self.data.continue_watching
    }

    fn upsert_progress(&mut self, progress: WatchProgress) {
        self.upsert_progress_in_memory(progress);
        self.persist();
    }

    fn upsert_progress_in_memory(&mut self, progress: WatchProgress) {
        self.data.continue_watching.retain(|p| p.movie_id != progress.movie_id);
        self.data.continue_watching.insert(0, progress);
        self.dirty = true;
    }

    fn flush(&mut self) {
        if self.dirty {
            self.persist();
        }
    }

    fn remove_progress(&mut self, movie_id: &str) {
        self.data.continue_watching.retain(|p| p.movie_id != movie_id);
        self.persist();
    }

    fn clear_history(&mut self) {
        self.data.continue_watching.clear();
        self.persist();
    }
}

/// Clean empty in-memory fallback store used if no user config directory exists.
#[derive(Default)]
pub struct InMemoryLibraryStore {
    data: LibrarySnapshot,
}

impl LibraryStore for InMemoryLibraryStore {
    fn favorites(&self) -> &[Movie] {
        &self.data.favorites
    }

    fn is_favorite(&self, movie_id: &str) -> bool {
        self.data.favorites.iter().any(|m| m.id == movie_id)
    }

    fn toggle_favorite(&mut self, movie: Movie) -> bool {
        if let Some(pos) = self.data.favorites.iter().position(|m| m.id == movie.id) {
            self.data.favorites.remove(pos);
            false
        } else {
            self.data.favorites.push(movie);
            true
        }
    }

    fn update_favorite_palette(&mut self, movie_id: &str, primary_rgb: [u8; 3], accent_rgb: [u8; 3]) {
        if let Some(movie) = self.data.favorites.iter_mut().find(|m| m.id == movie_id) {
            movie.primary_rgb = primary_rgb;
            movie.accent_rgb = accent_rgb;
        }
    }

    fn continue_watching(&self) -> &[WatchProgress] {
        &self.data.continue_watching
    }

    fn upsert_progress(&mut self, progress: WatchProgress) {
        self.data.continue_watching.retain(|p| p.movie_id != progress.movie_id);
        self.data.continue_watching.insert(0, progress);
    }

    fn remove_progress(&mut self, movie_id: &str) {
        self.data.continue_watching.retain(|p| p.movie_id != movie_id);
    }

    fn clear_history(&mut self) {
        self.data.continue_watching.clear();
    }
}
