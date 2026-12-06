use std::sync::Arc;

use iced::Task;
use openvault_core::models::DownloadItem;
use openvault_core::torrent::DownloadManager;

use crate::app::OpenVaultApp;
use crate::message::Message;
use crate::screen::Screen;
use crate::tasks_downloads;

impl OpenVaultApp {
    pub(crate) fn on_download_manager_ready(
        &mut self,
        result: Result<Arc<DownloadManager>, String>,
    ) {
        match result {
            Ok(mgr) => {
                self.live_downloads = mgr.snapshot_items();
                self.disk_usage_gb = mgr.disk_usage_gb();
                self.download_manager = Some(mgr);
            }
            Err(e) => {
                self.download_notice = Some(format!("Motor de descargas no disponible: {e}"));
            }
        }
    }

    pub(crate) fn start_real_download(&mut self, id: &str) -> Task<Message> {
        let Some(movie) = self.find_movie(id) else {
            return Task::none();
        };
        let Some(source) = movie
            .sources
            .get(self.selected_quality_idx)
            .or_else(|| movie.sources.first())
            .cloned()
        else {
            self.download_notice =
                Some("No hay fuentes torrent disponibles para esta película.".to_string());
            self.previous_screen = self.screen;
            self.screen = Screen::Downloads;
            return Task::none();
        };
        let Some(mgr) = self.download_manager.clone() else {
            self.download_notice =
                Some("El motor de descargas todavía se está inicializando...".to_string());
            self.previous_screen = self.screen;
            self.screen = Screen::Downloads;
            return Task::none();
        };

        self.previous_screen = self.screen;
        self.screen = Screen::Downloads;
        self.download_notice =
            Some("Conectando peers y descargando metadatos...".to_string());
        tasks_downloads::start_download(mgr, movie, source)
    }

    pub(crate) fn on_download_started(
        &mut self,
        result: Result<DownloadItem, String>,
    ) -> Task<Message> {
        let mut sub_task = Task::none();
        match result {
            Ok(item) => {
                self.download_notice = None;
                if let Some(mgr) = self.download_manager.as_ref()
                    && let Some((target_dir, video_stem)) = mgr.movie_dir_and_stem(&item.movie_id)
                    && let Some(movie) = self.find_movie(&item.movie_id)
                    && !movie.imdb_code.is_empty()
                {
                    sub_task = tasks_downloads::download_movie_subtitles(
                        self.config.subtitles_api_url.clone(),
                        movie.imdb_code,
                        target_dir,
                        video_stem,
                    );
                }
            }
            Err(e) => self.download_notice = Some(format!("Error al iniciar descarga: {e}")),
        }
        Task::batch([self.refresh_downloads_snapshot(), sub_task])
    }

    pub(crate) fn toggle_real_download_pause(&mut self, id: String) -> Task<Message> {
        let Some(mgr) = self.download_manager.clone() else {
            return Task::none();
        };
        tasks_downloads::toggle_pause(mgr, id)
    }

    pub(crate) fn remove_real_download(&mut self, id: String) -> Task<Message> {
        let Some(mgr) = self.download_manager.clone() else {
            return Task::none();
        };
        tasks_downloads::remove_download(mgr, id)
    }

    pub(crate) fn on_download_action_done(
        &mut self,
        result: Result<String, String>,
    ) -> Task<Message> {
        if let Err(e) = result {
            self.download_notice = Some(format!("Error en descarga: {e}"));
        }
        self.refresh_downloads_snapshot()
    }

    pub(crate) fn refresh_downloads_snapshot(&mut self) -> Task<Message> {
        let Some(mgr) = self.download_manager.clone() else {
            return Task::none();
        };
        self.live_downloads = mgr.snapshot_items();
        self.disk_usage_gb = mgr.disk_usage_gb();
        let finished = mgr.take_finished_ids();
        if finished.is_empty() {
            Task::none()
        } else {
            Task::batch(
                finished
                    .into_iter()
                    .map(|id| tasks_downloads::release_torrent(Arc::clone(&mgr), id)),
            )
        }
    }

    pub(crate) fn has_active_downloads(&self) -> bool {
        self.download_manager.as_ref().is_some_and(|m| m.has_active())
    }
}
