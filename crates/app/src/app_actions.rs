use std::path::PathBuf;

use iced::Task;
use openvault_core::models::Movie;

use crate::app::OpenVaultApp;
use crate::message::{LoadedImage, Message};
use crate::screen::Screen;
use crate::tasks;
use crate::tasks_stream::StreamRequest;

impl OpenVaultApp {
    pub(crate) fn save_config(&mut self) -> Task<Message> {
        match self.config.save() {
            Ok(()) => {
                self.images.set_catalog_url(&self.config.catalog_api_url);
                self.shell.set_status_notice(Some("Ajustes guardados. Recargando catálogo...".into()));
                self.catalog.mark_loading_catalog();
                tasks::fetch_catalog(self.services.http.clone(), self.config.tmdb_api_key.clone())
            }
            Err(e) => {
                self.shell.set_status_notice(Some(format!("Error al guardar: {e}")));
                Task::none()
            }
        }
    }

    pub(crate) fn toggle_favorite(&mut self, id: &str) -> Task<Message> {
        let Some(movie) = self.find_movie(id).cloned() else { return Task::none() };
        if self.services.library.toggle_favorite(movie.clone()) {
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

    pub(crate) fn navigate(&mut self, screen: Screen) -> Task<Message> {
        let stop = if self.shell.screen() == Screen::Player && screen != Screen::Player {
            self.playback.stop(&mut *self.services.library)
        } else {
            Task::none()
        };
        self.shell.navigate(screen);
        Task::batch([stop, self.ensure_screen_images()])
    }

    pub(crate) fn go_back(&mut self) -> Task<Message> {
        let stop = if self.shell.screen() == Screen::Player {
            self.playback.stop(&mut *self.services.library)
        } else {
            Task::none()
        };
        self.playback.close_sub_menu();
        self.shell.go_back();
        Task::batch([stop, self.ensure_screen_images()])
    }

    pub(crate) fn open_detail(&mut self, id: String) -> Task<Message> {
        self.shell.enter_overlay(Screen::Detail);
        let detail = self.catalog.prepare_detail(&id, &self.services.http, &self.config);
        Task::batch([self.enqueue_movie_media(&id), detail])
    }

    pub(crate) fn open_player(&mut self, id: String) -> Task<Message> {
        let stop_task = self.playback.stop(&mut *self.services.library);
        let start_secs = self.services.library.continue_watching().iter()
            .find(|p| p.movie_id == id).map_or(0, |p| p.position_secs);
        let movie = self.find_movie(&id).cloned();
        let est_dur = movie.as_ref().map_or(7200, |m| u64::from(m.runtime_mins).saturating_mul(60));

        if let Some(path) = self.downloads.local_video_path(&id) {
            let q = self.downloads.quality_for(&id).map(str::to_string)
                .or_else(|| movie.as_ref().and_then(|m| m.sources.first()).map(|s| s.quality.clone()))
                .unwrap_or_else(|| "1080p".into());
            self.playback.prepare_session(start_secs, est_dur, "Iniciando reproducción offline...");
            if let Ok(true) = self.playback.launch_offline(
                id.clone(), movie.as_ref(), &path, q, start_secs, self.mpv_ipc_path(),
            ) {
                self.select_for_player(&id);
                self.shell.enter_overlay(Screen::Player);
            }
            return stop_task;
        }

        self.select_for_player(&id);
        self.shell.enter_overlay(Screen::Player);
        self.playback.prepare_session(start_secs, est_dur, "Conectando peers para streaming instantáneo...");

        let (Some(movie), Some(session_path)) =
            (movie, self.session_dir.as_ref().map(|d| d.path().to_path_buf()))
        else {
            return stop_task;
        };
        let preferred_source = movie.sources.get(self.catalog.selected_quality_idx())
            .or_else(|| movie.sources.first()).cloned();
        let stream_task = self.playback.start_stream(StreamRequest {
            http: self.services.http.clone(),
            engine: self.downloads.shared_engine(),
            session_path,
            tmdb_api_key: self.config.tmdb_api_key.clone(),
            torrent_api_url: self.config.catalog_api_url.clone(),
            subtitles_api_url: self.config.subtitles_api_url.clone(),
            movie,
            preferred_source,
            start_secs,
        });
        Task::batch([stop_task, stream_task])
    }

    pub(crate) fn start_download(&mut self, id: &str) -> Task<Message> {
        let Some(movie) = self.find_movie(id).cloned() else { return Task::none() };
        self.shell.navigate(Screen::Downloads);
        self.downloads.start(movie, self.catalog.selected_quality_idx())
    }

    pub(crate) fn test_connections(&mut self) -> Task<Message> {
        self.shell.set_status_notice(Some("Probando conexión...".into()));
        tasks::test_connections(
            self.services.http.clone(),
            self.config.tmdb_api_key.clone(),
            self.config.catalog_api_url.clone(),
        )
    }

    pub(crate) fn on_image_loaded(
        &mut self, url: String, result: Result<LoadedImage, String>, is_vhs: bool, movie_id: Option<String>,
    ) {
        if let Some((p, a)) = self.images.on_loaded(url, result, is_vhs, movie_id.as_deref())
            && let Some(id) = movie_id
        {
            self.apply_palette(&id, p, a);
        }
    }

    pub(crate) fn enqueue_movie_media(&mut self, id: &str) -> Task<Message> {
        let Some(m) = self.find_movie(id) else { return Task::none() };
        let (mid, poster, backdrop) = (m.id.clone(), m.poster_url.clone(), m.backdrop_url.clone());
        let batch: Vec<_> = [poster.as_deref(), backdrop.as_deref()].into_iter().flatten()
            .filter_map(|u| self.images.request_url(u, false, Some(&mid))).collect();
        Task::batch(batch)
    }

    pub(crate) fn ensure_screen_images(&mut self) -> Task<Message> {
        match self.shell.screen() {
            Screen::Home => Task::batch([
                self.images.enqueue_movies(self.catalog.store().trending(), true),
                self.images.enqueue_movies(self.catalog.store().top_rated(), false),
            ]),
            Screen::Search => self.images.enqueue_movies(self.catalog.store().search_results(), false),
            Screen::VhsShelf => self.images.enqueue_vhs_favorites(self.services.library.favorites()),
            _ => Task::none(),
        }
    }

    pub(crate) fn apply_palette(&mut self, id: &str, primary: [u8; 3], accent: [u8; 3]) {
        self.services.library.update_favorite_palette(id, primary, accent);
        self.catalog.apply_palette(id, primary, accent);
    }

    pub(crate) fn find_movie(&self, id: &str) -> Option<&Movie> {
        self.catalog.get(id).or_else(|| self.services.library.favorites().iter().find(|m| m.id == id))
    }

    pub(crate) fn mpv_ipc_path(&self) -> PathBuf {
        let base = self.session_dir.as_ref().map(|d| d.path().to_path_buf()).unwrap_or_else(std::env::temp_dir);
        base.join(format!("mpv-{}.sock", std::process::id()))
    }

    fn select_for_player(&mut self, id: &str) {
        if self.catalog.selected_movie_id() != Some(id) {
            let _ = self.catalog.prepare_detail(id, &self.services.http, &self.config);
        }
    }
}
