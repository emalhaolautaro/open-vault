use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use openvault_core::models::{Movie, WatchProgress};
use openvault_core::player::{MpvLaunchOptions, MpvSession, find_local_subtitles};
use openvault_core::torrent::EphemeralStream;
use tokio::sync::Mutex;

use crate::app::OpenVaultApp;
use crate::message::Message;
use crate::screen::Screen;
use crate::tasks_stream::{self, StreamStartedPayload, spawn_fallback_player};

pub struct ActivePlayback {
    pub movie_id: String,
    pub title: String,
    pub quality: String,
    pub mpv: MpvSession,
    pub stream: Option<Arc<Mutex<Option<EphemeralStream>>>>,
}

impl OpenVaultApp {
    pub(crate) fn open_player(&mut self, id: String) -> Task<Message> {
        let stop_task = self.stop_active_playback();
        let start_secs = self.saved_position_secs(&id);
        let movie = self.find_movie(&id);

        if let Some(path) = self.download_manager.as_ref().and_then(|m| m.local_video_path(&id)) {
            self.launch_offline_player(id, movie.as_ref(), &path, start_secs);
            return stop_task;
        }

        self.enter_player_screen(&id, start_secs);

        if let Some(movie) = movie
            && let Some(session_path) = self.session_dir.as_ref().map(|d| d.path().to_path_buf())
        {
            let preferred_source = movie
                .sources
                .get(self.selected_quality_idx)
                .or_else(|| movie.sources.first())
                .cloned();
            self.download_notice = Some("Conectando peers para streaming instantáneo...".into());
            let task = tasks_stream::start_instant_stream(tasks_stream::StreamRequest {
                session_path,
                tmdb_api_key: self.config.tmdb_api_key.clone(),
                torrent_api_url: self.config.catalog_api_url.clone(),
                subtitles_api_url: self.config.subtitles_api_url.clone(),
                movie,
                preferred_source,
                start_secs,
            });
            return Task::batch([stop_task, task]);
        }

        stop_task
    }

    pub(crate) fn on_stream_ready(&mut self, res: Result<StreamStartedPayload, String>) -> Task<Message> {
        let payload = match res {
            Ok(p) => p,
            Err(e) => {
                self.download_notice = Some(format!("Error de streaming: {e}"));
                return Task::none();
            }
        };
        let opts = MpvLaunchOptions {
            target: payload.url,
            title: payload.title.clone(),
            start_secs: payload.start_secs,
            subtitle_paths: payload.subtitle_paths,
            ipc_path: self.mpv_ipc_path(),
        };
        match MpvSession::launch(&opts) {
            Ok(mpv) => {
                self.active_playback = Some(ActivePlayback {
                    movie_id: payload.movie_id,
                    title: payload.title,
                    quality: payload.quality,
                    mpv,
                    stream: Some(payload.stream),
                });
                self.download_notice = Some("Streaming activo en mpv".into());
                Task::none()
            }
            Err(e) => {
                self.download_notice = Some(format!("Error al abrir mpv: {e}"));
                tasks_stream::stop_ephemeral_stream(payload.stream)
            }
        }
    }

    pub(crate) fn on_mpv_tick(&mut self) -> Task<Message> {
        if self.active_playback.as_mut().is_some_and(|pb| pb.mpv.is_running()) {
            return self
                .active_playback
                .as_ref()
                .map(|pb| tasks_stream::poll_mpv_progress(pb.mpv.ipc_path().to_path_buf()))
                .unwrap_or_else(Task::none);
        }
        let Some(pb) = self.active_playback.take() else { return Task::none() };
        let stop_task = pb.stream.map(tasks_stream::stop_ephemeral_stream).unwrap_or_else(Task::none);
        if self.screen == Screen::Player {
            return Task::batch([stop_task, self.go_back()]);
        }
        stop_task
    }

    pub(crate) fn on_mpv_progress(&mut self, progress: Option<(u64, u64)>) {
        if let Some((pos, dur)) = progress
            && dur > 0
            && let Some(pb) = &self.active_playback
        {
            self.player_pos_secs = pos;
            self.services.library.upsert_progress(WatchProgress {
                movie_id: pb.movie_id.clone(),
                title: pb.title.clone(),
                position_secs: pos,
                duration_secs: dur,
                quality: pb.quality.clone(),
                subtitle_lang: "Español".into(),
            });
        }
    }

    pub(crate) fn seek_relative(&mut self, delta: i64) {
        let max_secs = self
            .selected_movie_id
            .as_deref()
            .and_then(|id| self.find_movie(id))
            .map(|m| u64::from(m.runtime_mins).saturating_mul(60))
            .unwrap_or(7200);
        let next = if delta >= 0 { self.player_pos_secs.saturating_add(delta as u64) } else { self.player_pos_secs.saturating_sub(delta.unsigned_abs()) };
        self.player_pos_secs = next.min(max_secs);
    }

    fn launch_offline_player(&mut self, id: String, movie: Option<&Movie>, path: &Path, start_secs: u64) {
        let title = movie
            .map(|m| m.title.clone())
            .unwrap_or_else(|| path.file_name().and_then(|n| n.to_str()).unwrap_or("video").into());
        let quality = self
            .live_downloads
            .iter()
            .find(|d| d.movie_id == id)
            .map(|d| d.quality.clone())
            .or_else(|| movie.and_then(|m| m.sources.first()).map(|s| s.quality.clone()))
            .unwrap_or_else(|| "1080p".into());
        let opts = MpvLaunchOptions {
            target: path.to_string_lossy().into_owned(),
            title: title.clone(),
            start_secs,
            subtitle_paths: find_local_subtitles(path),
            ipc_path: self.mpv_ipc_path(),
        };
        match MpvSession::launch(&opts) {
            Ok(mpv) => {
                self.active_playback =
                    Some(ActivePlayback { movie_id: id, title: title.clone(), quality, mpv, stream: None });
                self.download_notice = Some(format!("Reproduciendo offline en mpv: {title}"));
            }
            Err(_) => match spawn_fallback_player(path) {
                Ok(()) => self.download_notice = Some(format!("Reproduciendo offline: {title}")),
                Err(e) => self.download_notice = Some(format!("No se pudo abrir reproductor externo: {e}")),
            },
        }
    }

    fn stop_active_playback(&mut self) -> Task<Message> {
        let Some(mut pb) = self.active_playback.take() else { return Task::none() };
        pb.mpv.terminate();
        pb.stream.map(tasks_stream::stop_ephemeral_stream).unwrap_or_else(Task::none)
    }

    fn enter_player_screen(&mut self, id: &str, start_secs: u64) {
        if self.screen != Screen::Player {
            self.previous_screen = self.screen;
        }
        self.player_pos_secs = start_secs;
        self.player_active_sub = self.find_movie(id).and_then(|m| {
            self.services.subtitles.available_for(&m.imdb_code).into_iter().find(|t| t.active).map(|t| t.id)
        });
        self.selected_movie_id = Some(id.to_string());
        self.player_playing = true;
        self.player_sub_menu_open = false;
        self.screen = Screen::Player;
    }

    fn saved_position_secs(&self, id: &str) -> u64 {
        self.services.library.continue_watching().into_iter().find(|p| p.movie_id == id).map(|p| p.position_secs).unwrap_or(0)
    }

    fn mpv_ipc_path(&self) -> PathBuf {
        let base = self.session_dir.as_ref().map(|d| d.path().to_path_buf()).unwrap_or_else(std::env::temp_dir);
        base.join(format!("mpv-{}.sock", std::process::id()))
    }
}
