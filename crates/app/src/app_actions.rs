use iced::Task;
use openvault_core::models::Movie;

use crate::app::OpenVaultApp;
use crate::message::Message;
use crate::screen::Screen;
use crate::tasks;

impl OpenVaultApp {
    pub(crate) fn save_config(&mut self) -> Task<Message> {
        match self.config.save() {
            Ok(()) => {
                self.status_notice = Some("Ajustes guardados. Recargando catálogo...".to_string());
                self.loading_catalog = true;
                tasks::fetch_catalog(self.config.tmdb_api_key.clone())
            }
            Err(e) => {
                self.status_notice = Some(format!("Error al guardar: {e}"));
                Task::none()
            }
        }
    }

    pub(crate) fn toggle_favorite(&mut self, id: &str) -> Task<Message> {
        let Some(movie) = self.find_movie(id) else {
            return Task::none();
        };
        let added = self.services.library.toggle_favorite(movie.clone());
        if added {
            if let Some(url) = movie.poster_url.as_deref() {
                if let Some((primary, accent)) = self.images.promote_to_vhs(&movie.id, url) {
                    self.apply_palette(&movie.id, primary, accent);
                } else if let Some(task) = self.images.request_url(url, true, Some(&movie.id)) {
                    return task;
                }
            }
        } else {
            self.images.remove_vhs_movie(&movie.id);
        }
        Task::none()
    }

    pub(crate) fn start_download(&mut self, id: &str) {
        if let Some(movie) = self.find_movie(id)
            && let Some(source) = movie
                .sources
                .get(self.selected_quality_idx)
                .or_else(|| movie.sources.first())
        {
            self.services.downloads.enqueue(&movie, source);
            self.previous_screen = self.screen;
            self.screen = Screen::Downloads;
        }
    }

    pub(crate) fn enqueue_movie_media(&mut self, id: &str) -> Task<Message> {
        let Some(movie) = self.find_movie(id) else {
            return Task::none();
        };
        let urls = [movie.poster_url.as_deref(), movie.backdrop_url.as_deref()];
        let batch: Vec<_> = urls
            .into_iter()
            .flatten()
            .filter_map(|url| self.images.request_url(url, false, Some(&movie.id)))
            .collect();
        Task::batch(batch)
    }

    pub(crate) fn apply_palette(&mut self, movie_id: &str, primary: [u8; 3], accent: [u8; 3]) {
        self.services.library.update_favorite_palette(movie_id, primary, accent);
        for movie in self
            .live_movies
            .iter_mut()
            .chain(self.top_rated_movies.iter_mut())
            .chain(self.search_movies.iter_mut())
        {
            if movie.id == movie_id {
                movie.primary_rgb = primary;
                movie.accent_rgb = accent;
            }
        }
    }

    pub(crate) fn find_movie(&self, id: &str) -> Option<Movie> {
        self.live_movies
            .iter()
            .find(|m| m.id == id)
            .or_else(|| self.top_rated_movies.iter().find(|m| m.id == id))
            .or_else(|| self.search_movies.iter().find(|m| m.id == id))
            .cloned()
            .or_else(|| self.services.library.favorites().into_iter().find(|m| m.id == id))
            .or_else(|| self.services.catalog.get_by_id(id))
    }
}
