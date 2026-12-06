use std::path::Path;
use std::process::Command;

use crate::app::OpenVaultApp;
use crate::screen::Screen;

impl OpenVaultApp {
    pub(crate) fn open_player(&mut self, id: String) {
        if let Some(path) = self
            .download_manager
            .as_ref()
            .and_then(|mgr| mgr.local_video_path(&id))
        {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("video")
                .to_string();
            match spawn_local_player(&path) {
                Ok(()) => {
                    self.download_notice = Some(format!("Reproduciendo offline: {file_name}"));
                }
                Err(e) => {
                    self.download_notice =
                        Some(format!("No se pudo abrir reproductor externo: {e}"));
                }
            }
            return;
        }

        if self.screen != Screen::Player {
            self.previous_screen = self.screen;
        }
        self.player_pos_secs = self
            .services
            .library
            .continue_watching()
            .into_iter()
            .find(|p| p.movie_id == id)
            .map(|p| p.position_secs)
            .unwrap_or(0);

        self.player_active_sub = self.find_movie(&id).and_then(|movie| {
            self.services
                .subtitles
                .available_for(&movie.imdb_code)
                .into_iter()
                .find(|t| t.active)
                .map(|t| t.id)
        });

        self.selected_movie_id = Some(id);
        self.player_playing = true;
        self.player_sub_menu_open = false;
        self.screen = Screen::Player;
    }

    pub(crate) fn seek_relative(&mut self, delta: i64) {
        let max_secs = self
            .selected_movie_id
            .as_deref()
            .and_then(|id| self.find_movie(id))
            .map(|m| u64::from(m.runtime_mins).saturating_mul(60))
            .unwrap_or(7200);

        let next = if delta >= 0 {
            self.player_pos_secs.saturating_add(delta as u64)
        } else {
            self.player_pos_secs.saturating_sub(delta.unsigned_abs())
        };
        self.player_pos_secs = next.min(max_secs);
    }
}

fn spawn_local_player(path: &Path) -> Result<(), String> {
    if Command::new("mpv").arg(path).spawn().is_ok() {
        return Ok(());
    }
    if Command::new("vlc").arg(path).spawn().is_ok() {
        return Ok(());
    }
    spawn_os_opener(path)
}

#[cfg(target_os = "linux")]
fn spawn_os_opener(path: &Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn spawn_os_opener(path: &Path) -> Result<(), String> {
    Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
fn spawn_os_opener(path: &Path) -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn spawn_os_opener(_path: &Path) -> Result<(), String> {
    Err("Plataforma no soportada para reproductor externo".to_string())
}
