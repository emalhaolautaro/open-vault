use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::Task;
use openvault_core::models::{Movie, SubtitleTrack, WatchProgress};
use openvault_core::player::{MpvLaunchOptions, find_local_subtitles};
use openvault_core::ports::{LibraryStore, VideoBackend};
use openvault_core::services::MpvVideoBackend;
use openvault_core::torrent::EphemeralStream;
use tokio::sync::Mutex;

use crate::message::Message;
use crate::tasks_stream::{self, StreamRequest, StreamStartedPayload, spawn_fallback_player};

const PROGRESS_FLUSH_INTERVAL: Duration = Duration::from_secs(30);

struct ActivePlayback {
    movie_id: String,
    title: String,
    quality: String,
    backend: Arc<dyn VideoBackend>,
    stream: Option<Arc<Mutex<Option<EphemeralStream>>>>,
}

#[derive(Default)]
pub struct PlaybackState {
    active: Option<ActivePlayback>,
    playing: bool,
    pos_secs: u64,
    duration_secs: u64,
    sub_menu_open: bool,
    active_sub_id: Option<String>,
    subtitles: Vec<SubtitleTrack>,
    notice: Option<String>,
    last_persisted_at: Option<Instant>,
}

impl PlaybackState {
    pub fn is_active(&self) -> bool { self.active.is_some() }
    pub fn playing(&self) -> bool { self.playing }
    pub fn pos_secs(&self) -> u64 { self.pos_secs }
    pub fn duration_secs(&self) -> u64 { self.duration_secs }
    pub fn sub_menu_open(&self) -> bool { self.sub_menu_open }
    pub fn active_sub_id(&self) -> Option<&str> { self.active_sub_id.as_deref() }
    pub fn subtitles(&self) -> &[SubtitleTrack] { &self.subtitles }
    pub fn notice(&self) -> Option<&str> { self.notice.as_deref() }
    pub fn toggle_sub_menu(&mut self) { self.sub_menu_open = !self.sub_menu_open; }
    pub fn close_sub_menu(&mut self) { self.sub_menu_open = false; }

    pub fn prepare_session(&mut self, start_secs: u64, est_duration_secs: u64, notice: &str) {
        self.pos_secs = start_secs;
        self.duration_secs = est_duration_secs.max(1);
        self.playing = true;
        self.sub_menu_open = false;
        self.subtitles.clear();
        self.active_sub_id = None;
        self.notice = Some(notice.to_string());
        self.last_persisted_at = None;
    }

    pub fn start_stream(&mut self, req: StreamRequest) -> Task<Message> {
        tasks_stream::start_instant_stream(req)
    }

    pub fn launch_offline(
        &mut self, id: String, movie: Option<&Movie>, path: &Path, quality: String, start_secs: u64, ipc_path: PathBuf,
    ) -> Result<bool, String> {
        let title = movie.map(|m| m.title.clone())
            .unwrap_or_else(|| path.file_name().and_then(|n| n.to_str()).unwrap_or("video").into());
        let opts = MpvLaunchOptions {
            target: path.to_string_lossy().into_owned(),
            title: title.clone(),
            start_secs,
            subtitle_paths: find_local_subtitles(path),
            ipc_path,
            auth_token: None,
        };
        if self.activate_mpv(id, quality, &opts, None, format!("Reproduciendo offline: {title}")).is_ok() {
            Ok(true)
        } else {
            spawn_fallback_player(path).map(|()| false)
        }
    }

    pub fn on_stream_ready(&mut self, res: Result<StreamStartedPayload, String>, ipc_path: PathBuf) -> Task<Message> {
        let payload = match res {
            Ok(p) => p,
            Err(e) => { self.notice = Some(format!("Error de streaming: {e}")); return Task::none(); }
        };
        let opts = MpvLaunchOptions {
            target: payload.url,
            title: payload.title,
            start_secs: payload.start_secs,
            subtitle_paths: payload.subtitle_paths,
            ipc_path,
            auth_token: payload.auth_token,
        };
        let stream = Some(Arc::clone(&payload.stream));
        match self.activate_mpv(payload.movie_id, payload.quality, &opts, stream, "Streaming directo activo en mpv".into()) {
            Ok(()) => Task::none(),
            Err(e) => {
                self.notice = Some(format!("Error al abrir mpv: {e}"));
                tasks_stream::stop_ephemeral_stream(payload.stream)
            }
        }
    }

    fn activate_mpv(
        &mut self, movie_id: String, quality: String, opts: &MpvLaunchOptions,
        stream: Option<Arc<Mutex<Option<EphemeralStream>>>>, notice: String,
    ) -> Result<(), String> {
        let backend = MpvVideoBackend::launch(opts)?;
        self.set_loaded_subtitles(&opts.subtitle_paths);
        self.notice = Some(notice);
        self.active = Some(ActivePlayback { movie_id, title: opts.title.clone(), quality, backend, stream });
        Ok(())
    }

    pub fn toggle_play(&mut self, library: &mut dyn LibraryStore) -> Task<Message> {
        self.playing = !self.playing;
        let paused = !self.playing;
        if paused {
            library.flush();
            self.last_persisted_at = Some(Instant::now());
        }
        let Some(pb) = &self.active else { return Task::none() };
        let backend = Arc::clone(&pb.backend);
        Task::perform(async move { backend.set_paused(paused).await }, Message::PlayerControlDone)
    }

    pub fn seek_relative(&mut self, delta: i64, fallback_max_secs: u64) -> Task<Message> {
        let max_secs = if self.duration_secs > 0 { self.duration_secs } else { fallback_max_secs.max(1) };
        let next = if delta >= 0 { self.pos_secs.saturating_add(delta as u64) } else { self.pos_secs.saturating_sub(delta.unsigned_abs()) };
        self.pos_secs = next.min(max_secs);
        let Some(pb) = &self.active else { return Task::none() };
        let backend = Arc::clone(&pb.backend);
        Task::perform(async move { backend.seek_relative(delta).await }, Message::PlayerControlDone)
    }

    pub fn select_subtitle(&mut self, sub_id: Option<String>) -> Task<Message> {
        let sid = sub_id.as_deref().and_then(|s| s.parse::<u32>().ok());
        self.active_sub_id = sub_id;
        self.sub_menu_open = false;
        let Some(pb) = &self.active else { return Task::none() };
        let backend = Arc::clone(&pb.backend);
        Task::perform(async move { backend.set_subtitle(sid).await }, Message::PlayerControlDone)
    }

    pub fn on_control_done(&mut self, res: Result<(), String>) {
        if let Err(e) = res { self.notice = Some(format!("Control IPC: {e}")); }
    }

    pub fn on_tick(&mut self, library: &mut dyn LibraryStore) -> (Task<Message>, bool) {
        if let Some(pb) = &self.active && pb.backend.is_alive() {
            let backend = Arc::clone(&pb.backend);
            return (Task::perform(async move { backend.poll_progress().await }, Message::MpvProgress), false);
        }
        let Some(pb) = self.active.take() else { return (Task::none(), false) };
        library.flush();
        (pb.stream.map(tasks_stream::stop_ephemeral_stream).unwrap_or_else(Task::none), true)
    }

    pub fn on_progress(&mut self, progress: Option<(u64, u64)>, library: &mut dyn LibraryStore) {
        let Some((pos, dur)) = progress.filter(|(_, d)| *d > 0) else { return };
        let Some(pb) = &self.active else { return };
        self.pos_secs = pos;
        self.duration_secs = dur;
        let sub_lang = self.active_sub_id.as_deref()
            .and_then(|id| self.subtitles.iter().find(|t| t.id == id))
            .map(|t| t.language.clone())
            .unwrap_or_else(|| "Sin subtítulos".into());
        library.upsert_progress_in_memory(WatchProgress {
            movie_id: pb.movie_id.clone(), title: pb.title.clone(), position_secs: pos,
            duration_secs: dur, quality: pb.quality.clone(), subtitle_lang: sub_lang,
        });
        if self.last_persisted_at.is_none_or(|t| t.elapsed() >= PROGRESS_FLUSH_INTERVAL) {
            library.flush();
            self.last_persisted_at = Some(Instant::now());
        }
    }

    pub fn stop(&mut self, library: &mut dyn LibraryStore) -> Task<Message> {
        library.flush();
        let Some(pb) = self.active.take() else { return Task::none() };
        pb.backend.stop();
        pb.stream.map(tasks_stream::stop_ephemeral_stream).unwrap_or_else(Task::none)
    }

    fn set_loaded_subtitles(&mut self, paths: &[PathBuf]) {
        self.subtitles = paths.iter().enumerate().map(|(idx, p)| {
            let code = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.rsplit('.').next()).unwrap_or("sub");
            SubtitleTrack { id: (idx + 1).to_string(), language: code.to_uppercase(), source: "SRT".into(), active: idx == 0 }
        }).collect();
        self.active_sub_id = self.subtitles.first().map(|t| t.id.clone());
    }
}
