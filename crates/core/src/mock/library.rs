use crate::mock::fixtures::{seed_subtitles, seed_watch_progress};
use crate::mock::movies::seed_movies;
use crate::models::{Movie, SubtitleTrack, WatchProgress};
use crate::ports::{LibraryStore, SubtitleProvider};

pub struct MockLibraryStore {
    favorites: Vec<Movie>,
    progress: Vec<WatchProgress>,
}

impl Default for MockLibraryStore {
    fn default() -> Self {
        let favorites = seed_movies().into_iter().take(2).collect();
        Self {
            favorites,
            progress: seed_watch_progress(),
        }
    }
}

impl LibraryStore for MockLibraryStore {
    fn favorites(&self) -> Vec<Movie> {
        self.favorites.clone()
    }

    fn is_favorite(&self, movie_id: &str) -> bool {
        self.favorites.iter().any(|m| m.id == movie_id)
    }

    fn toggle_favorite(&mut self, movie: Movie) -> bool {
        if let Some(pos) = self.favorites.iter().position(|m| m.id == movie.id) {
            self.favorites.remove(pos);
            false
        } else {
            self.favorites.push(movie);
            true
        }
    }

    fn update_favorite_palette(
        &mut self,
        movie_id: &str,
        primary_rgb: [u8; 3],
        accent_rgb: [u8; 3],
    ) {
        if let Some(movie) = self.favorites.iter_mut().find(|m| m.id == movie_id) {
            movie.primary_rgb = primary_rgb;
            movie.accent_rgb = accent_rgb;
        }
    }

    fn continue_watching(&self) -> Vec<WatchProgress> {
        self.progress.clone()
    }

    fn upsert_progress(&mut self, progress: WatchProgress) {
        self.progress.retain(|p| p.movie_id != progress.movie_id);
        self.progress.insert(0, progress);
    }

    fn remove_progress(&mut self, movie_id: &str) {
        self.progress.retain(|p| p.movie_id != movie_id);
    }

    fn clear_history(&mut self) {
        self.progress.clear();
    }
}

#[derive(Default)]
pub struct MockSubtitleProvider;

impl SubtitleProvider for MockSubtitleProvider {
    fn available_for(&self, imdb_code: &str) -> Vec<SubtitleTrack> {
        seed_subtitles(imdb_code)
    }
}
