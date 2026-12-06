use crate::models::{
    DownloadItem, Movie, SearchFilter, SubtitleTrack, TorrentSource, WatchProgress,
};

pub trait CatalogProvider: Send + Sync {
    fn featured(&self) -> Option<Movie>;
    fn trending(&self) -> Vec<Movie>;
    fn genres(&self) -> Vec<String>;
    fn search(&self, filter: &SearchFilter) -> Vec<Movie>;
    fn get_by_id(&self, id: &str) -> Option<Movie>;
}

pub trait LibraryStore: Send + Sync {
    fn favorites(&self) -> Vec<Movie>;
    fn is_favorite(&self, movie_id: &str) -> bool;
    fn toggle_favorite(&mut self, movie: Movie) -> bool;
    fn update_favorite_palette(
        &mut self,
        _movie_id: &str,
        _primary_rgb: [u8; 3],
        _accent_rgb: [u8; 3],
    ) {
    }
    fn continue_watching(&self) -> Vec<WatchProgress>;
    fn upsert_progress(&mut self, progress: WatchProgress);
    fn remove_progress(&mut self, movie_id: &str);
    fn clear_history(&mut self);
}

pub trait DownloadService: Send + Sync {
    fn items(&self) -> Vec<DownloadItem>;
    fn disk_usage_gb(&self) -> (f32, f32);
    fn enqueue(&mut self, movie: &Movie, source: &TorrentSource);
    fn toggle_pause(&mut self, movie_id: &str);
    fn cancel_or_remove(&mut self, movie_id: &str);
}

pub trait SubtitleProvider: Send + Sync {
    fn available_for(&self, imdb_code: &str) -> Vec<SubtitleTrack>;
}
