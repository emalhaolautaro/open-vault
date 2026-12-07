use std::future::Future;
use std::pin::Pin;

use crate::models::{Movie, WatchProgress};

#[cfg(any(test, feature = "mock"))]
use crate::models::{DownloadItem, SearchFilter, SubtitleTrack, TorrentSource};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait LibraryStore: Send + Sync {
    fn favorites(&self) -> &[Movie];
    fn is_favorite(&self, movie_id: &str) -> bool;
    fn toggle_favorite(&mut self, movie: Movie) -> bool;
    fn update_favorite_palette(
        &mut self,
        _movie_id: &str,
        _primary_rgb: [u8; 3],
        _accent_rgb: [u8; 3],
    ) {
    }
    fn continue_watching(&self) -> &[WatchProgress];
    fn upsert_progress(&mut self, progress: WatchProgress);
    fn upsert_progress_in_memory(&mut self, progress: WatchProgress) {
        self.upsert_progress(progress);
    }
    fn flush(&mut self) {}
    fn remove_progress(&mut self, movie_id: &str);
    fn clear_history(&mut self);
}

/// Abstracts external (`mpv` IPC) and future embedded (`wgpu`/`libmpv`) video playback engines.
pub trait VideoBackend: Send + Sync {
    fn is_alive(&self) -> bool;
    fn is_embedded(&self) -> bool {
        false
    }
    fn set_paused(&self, paused: bool) -> BoxFuture<'_, Result<(), String>>;
    fn toggle_pause(&self) -> BoxFuture<'_, Result<(), String>>;
    fn seek_relative(&self, delta_secs: i64) -> BoxFuture<'_, Result<(), String>>;
    fn set_subtitle(&self, sid: Option<u32>) -> BoxFuture<'_, Result<(), String>>;
    fn poll_progress(&self) -> BoxFuture<'_, Option<(u64, u64)>>;
    fn stop(&self);
}

#[cfg(any(test, feature = "mock"))]
pub trait CatalogProvider: Send + Sync {
    fn featured(&self) -> Option<Movie>;
    fn trending(&self) -> Vec<Movie>;
    fn genres(&self) -> Vec<String>;
    fn search(&self, filter: &SearchFilter) -> Vec<Movie>;
    fn get_by_id(&self, id: &str) -> Option<Movie>;
}

#[cfg(any(test, feature = "mock"))]
pub trait DownloadService: Send + Sync {
    fn items(&self) -> Vec<DownloadItem>;
    fn disk_usage_gb(&self) -> (f32, f32);
    fn enqueue(&mut self, movie: &Movie, source: &TorrentSource);
    fn toggle_pause(&mut self, movie_id: &str);
    fn cancel_or_remove(&mut self, movie_id: &str);
}

#[cfg(any(test, feature = "mock"))]
pub trait SubtitleProvider: Send + Sync {
    fn available_for(&self, imdb_code: &str) -> Vec<SubtitleTrack>;
}
