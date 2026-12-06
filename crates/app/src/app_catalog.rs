use iced::Task;
use openvault_core::models::{Movie, SearchFilter, SubtitleTrack};

use crate::app::OpenVaultApp;
use crate::message::Message;
use crate::screen::Screen;
use crate::tasks;

impl OpenVaultApp {
    pub(crate) fn trigger_search(&mut self) -> Task<Message> {
        self.search_page = 1;
        self.loading_more_search = false;
        self.loading_search = true;
        tasks::search_movies(self.config.tmdb_api_key.clone(), self.search_filter.clone())
    }

    pub(crate) fn load_more_search(&mut self) -> Task<Message> {
        if self.loading_more_search
            || self.loading_search
            || self.config.tmdb_api_key.trim().is_empty()
        {
            return Task::none();
        }
        self.loading_more_search = true;
        let next_page = self.search_page.saturating_add(1);
        tasks::search_movies_more(
            self.config.tmdb_api_key.clone(),
            self.search_filter.clone(),
            next_page,
        )
    }

    pub(crate) fn open_detail(&mut self, id: String) -> Task<Message> {
        if self.screen != Screen::Detail {
            self.previous_screen = self.screen;
        }
        if self.selected_movie_id.as_deref() != Some(id.as_str()) {
            self.detail_subtitles.clear();
        }
        let needs_details = self.find_movie(&id).is_some_and(|m| {
            m.runtime_mins == 0 || m.imdb_code.trim().is_empty() || m.sources.is_empty()
        }) || self.detail_subtitles.is_empty();
        let is_tmdb_id = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());

        let mut batch = vec![self.enqueue_movie_media(&id)];
        if needs_details && is_tmdb_id && !self.config.tmdb_api_key.trim().is_empty() {
            self.loading_detail = true;
            batch.push(tasks::fetch_movie_details(
                self.config.tmdb_api_key.clone(),
                self.config.catalog_api_url.clone(),
                self.config.subtitles_api_url.clone(),
                id.clone(),
            ));
        } else {
            self.loading_detail = false;
        }

        self.selected_movie_id = Some(id);
        self.selected_quality_idx = 0;
        self.screen = Screen::Detail;
        Task::batch(batch)
    }

    pub(crate) fn on_catalog_loaded(
        &mut self,
        result: Result<(Vec<Movie>, Vec<Movie>), String>,
    ) -> Task<Message> {
        self.loading_catalog = false;
        match result {
            Ok((movies, top_rated)) if !movies.is_empty() => {
                let count = movies.len();
                self.catalog_notice = None;
                if self.screen == Screen::Settings {
                    self.status_notice = Some(format!(
                        "Ajustes guardados · Catálogo actualizado ({count} películas)."
                    ));
                }
                if self.search_filter == SearchFilter::default() {
                    self.search_movies = movies.clone();
                    self.has_live_search = true;
                    self.search_page = 1;
                }
                self.live_movies = movies;
                self.top_rated_movies = top_rated;
                let trending_imgs = self.images.enqueue_movies(&self.live_movies, true);
                let top_rated_imgs = self.images.enqueue_movies(&self.top_rated_movies, false);
                Task::batch([trending_imgs, top_rated_imgs])
            }
            Ok(_) => {
                self.catalog_notice = Some("Catálogo remoto vacío · usando demo local".to_string());
                if self.screen == Screen::Settings {
                    self.status_notice = Some("Ajustes guardados · Sin resultados remotos.".into());
                }
                Task::none()
            }
            Err(e) => {
                self.catalog_notice = Some(if self.config.tmdb_api_key.trim().is_empty() {
                    e.clone()
                } else {
                    "Sin conexión · usando catálogo local".to_string()
                });
                if self.screen == Screen::Settings {
                    self.status_notice = Some(format!("Ajustes guardados · Error: {e}"));
                }
                Task::none()
            }
        }
    }

    pub(crate) fn on_search_loaded(&mut self, result: Result<Vec<Movie>, String>) -> Task<Message> {
        self.loading_search = false;
        match result {
            Ok(movies) => {
                self.search_movies = movies;
                self.has_live_search = true;
                self.search_page = 1;
                self.images.enqueue_movies(&self.search_movies, false)
            }
            Err(_) => Task::none(),
        }
    }

    pub(crate) fn on_search_more_loaded(
        &mut self,
        result: Result<Vec<Movie>, String>,
    ) -> Task<Message> {
        self.loading_more_search = false;
        let Ok(movies) = result else {
            return Task::none();
        };
        if movies.is_empty() {
            return Task::none();
        }
        self.search_page = self.search_page.saturating_add(1);
        let mut added = Vec::new();
        for movie in movies {
            if !self.search_movies.iter().any(|existing| existing.id == movie.id) {
                added.push(movie.clone());
                self.search_movies.push(movie);
            }
        }
        self.images.enqueue_movies(&added, false)
    }

    pub(crate) fn on_movie_details_loaded(
        &mut self,
        result: Result<(Movie, Vec<SubtitleTrack>), String>,
    ) -> Task<Message> {
        self.loading_detail = false;
        let Ok((detailed, subtitles)) = result else {
            return Task::none();
        };
        let target_id = detailed.id.clone();
        if self.selected_movie_id.as_deref() == Some(target_id.as_str()) {
            self.detail_subtitles = subtitles;
        }
        for movie in self
            .live_movies
            .iter_mut()
            .chain(self.top_rated_movies.iter_mut())
            .chain(self.search_movies.iter_mut())
        {
            if movie.id == target_id {
                merge_movie_details(movie, &detailed);
            }
        }
        self.enqueue_movie_media(&target_id)
    }

    pub(crate) fn ensure_screen_images(&mut self) -> Task<Message> {
        match self.screen {
            Screen::Home => Task::batch([
                self.images.enqueue_movies(&self.live_movies, true),
                self.images.enqueue_movies(&self.top_rated_movies, false),
            ]),
            Screen::Search => self.images.enqueue_movies(&self.search_movies, false),
            Screen::VhsShelf => {
                let favs = self.services.library.favorites();
                self.images.enqueue_vhs_favorites(&favs)
            }
            _ => Task::none(),
        }
    }
}

fn merge_movie_details(target: &mut Movie, src: &Movie) {
    if !src.imdb_code.is_empty() { target.imdb_code = src.imdb_code.clone(); }
    if src.runtime_mins > 0 { target.runtime_mins = src.runtime_mins; }
    if !src.director.is_empty() { target.director = src.director.clone(); }
    if !src.genres.is_empty() { target.genres = src.genres.clone(); }
    if !src.synopsis.is_empty() { target.synopsis = src.synopsis.clone(); }
    if src.poster_url.is_some() { target.poster_url = src.poster_url.clone(); }
    if src.backdrop_url.is_some() { target.backdrop_url = src.backdrop_url.clone(); }
    if !src.sources.is_empty() { target.sources = src.sources.clone(); }
}
