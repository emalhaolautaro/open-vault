use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use openvault_core::HttpClient;
use openvault_core::models::{DownloadItem, Movie};
use openvault_core::torrent::{DownloadManager, TorrentEngine};

use crate::message::Message;
use crate::tasks_downloads;

pub struct DownloadsState {
    manager: Option<Arc<DownloadManager>>,
    items: Vec<DownloadItem>,
    disk_usage_gb: (f32, f32),
    notice: Option<String>,
}

impl Default for DownloadsState {
    fn default() -> Self {
        Self {
            manager: None,
            items: Vec::new(),
            disk_usage_gb: (0.0, 50.0),
            notice: None,
        }
    }
}

impl DownloadsState {
    pub fn items(&self) -> &[DownloadItem] {
        &self.items
    }

    pub fn disk_usage_gb(&self) -> (f32, f32) {
        self.disk_usage_gb
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn has_active(&self) -> bool {
        self.manager.as_ref().is_some_and(|m| m.has_active())
    }

    pub fn is_downloaded(&self, movie_id: &str) -> bool {
        self.manager.as_ref().is_some_and(|m| m.is_downloaded(movie_id))
    }

    pub fn local_video_path(&self, movie_id: &str) -> Option<PathBuf> {
        self.manager.as_ref().and_then(|m| m.local_video_path(movie_id))
    }

    pub fn shared_engine(&self) -> Option<Arc<TorrentEngine>> {
        self.manager.as_ref().map(|m| m.engine())
    }

    pub fn quality_for(&self, movie_id: &str) -> Option<&str> {
        self.items.iter().find(|d| d.movie_id == movie_id).map(|d| d.quality.as_str())
    }

    pub fn on_ready(&mut self, result: Result<Arc<DownloadManager>, String>) {
        match result {
            Ok(mgr) => {
                self.items = mgr.snapshot_items();
                self.disk_usage_gb = mgr.disk_usage_gb();
                self.manager = Some(mgr);
            }
            Err(e) => {
                self.notice = Some(format!("Motor de descargas no disponible: {e}"));
            }
        }
    }

    pub fn start(&mut self, movie: Movie, selected_quality_idx: usize) -> Task<Message> {
        let Some(source) = movie
            .sources
            .get(selected_quality_idx)
            .or_else(|| movie.sources.first())
            .cloned()
        else {
            self.notice =
                Some("No hay fuentes torrent disponibles para esta película.".to_string());
            return Task::none();
        };
        let Some(mgr) = self.manager.clone() else {
            self.notice =
                Some("El motor de descargas todavía se está inicializando...".to_string());
            return Task::none();
        };
        self.notice = Some("Conectando peers y descargando metadatos...".to_string());
        tasks_downloads::start_download(mgr, movie, source)
    }

    pub fn on_started(
        &mut self,
        result: Result<DownloadItem, String>,
        http: &HttpClient,
        subtitles_api_url: &str,
        imdb_code: Option<String>,
    ) -> Task<Message> {
        let mut sub_task = Task::none();
        match result {
            Ok(item) => {
                self.notice = None;
                if let Some(mgr) = self.manager.as_ref()
                    && let Some((target_dir, video_stem)) = mgr.movie_dir_and_stem(&item.movie_id)
                    && let Some(imdb) = imdb_code.filter(|c| !c.is_empty())
                {
                    sub_task = tasks_downloads::download_movie_subtitles(
                        http.clone(),
                        subtitles_api_url.to_string(),
                        imdb,
                        target_dir,
                        video_stem,
                    );
                }
            }
            Err(e) => self.notice = Some(format!("Error al iniciar descarga: {e}")),
        }
        Task::batch([self.refresh_snapshot(), sub_task])
    }

    pub fn toggle_pause(&self, id: String) -> Task<Message> {
        let Some(mgr) = self.manager.clone() else {
            return Task::none();
        };
        tasks_downloads::toggle_pause(mgr, id)
    }

    pub fn remove(&self, id: String) -> Task<Message> {
        let Some(mgr) = self.manager.clone() else {
            return Task::none();
        };
        tasks_downloads::remove_download(mgr, id)
    }

    pub fn on_action_done(&mut self, result: Result<String, String>) -> Task<Message> {
        if let Err(e) = result {
            self.notice = Some(format!("Error en descarga: {e}"));
        }
        self.refresh_snapshot()
    }

    pub fn refresh_snapshot(&mut self) -> Task<Message> {
        let Some(mgr) = self.manager.clone() else {
            return Task::none();
        };
        self.items = mgr.snapshot_items();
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
}
