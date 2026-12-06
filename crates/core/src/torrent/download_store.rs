use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::models::{DownloadItem, DownloadState};
use crate::torrent::engine::TorrentStatsSnapshot;
use crate::torrent::security::is_allowed_video_file;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct DownloadEntry {
    pub(super) movie_id: String,
    pub(super) title: String,
    pub(super) quality: String,
    pub(super) total_gb: f32,
    pub(super) downloaded_gb: f32,
    pub(super) completed: bool,
    pub(super) video_file: Option<String>,
    #[serde(skip)]
    pub(super) torrent_id: Option<usize>,
}

impl DownloadEntry {
    pub(super) fn to_item(&self, state: DownloadState) -> DownloadItem {
        DownloadItem {
            movie_id: self.movie_id.clone(),
            title: self.title.clone(),
            quality: self.quality.clone(),
            downloaded_gb: self.downloaded_gb,
            total_gb: self.total_gb,
            state,
        }
    }
}

pub(super) fn state_from_stats(st: &TorrentStatsSnapshot) -> DownloadState {
    if st.finished {
        return DownloadState::Completed;
    }
    if st.paused {
        return DownloadState::Paused;
    }
    let rem = st.total_bytes.saturating_sub(st.downloaded_bytes);
    DownloadState::Downloading {
        speed_mbps: st.speed_mbps,
        peers: st.peers,
        eta: format_eta(rem, st.speed_mbps),
    }
}

pub(super) fn load_entries(dir: &Path) -> Vec<DownloadEntry> {
    let Ok(raw) = std::fs::read_to_string(dir.join("downloads.json")) else {
        return Vec::new();
    };
    let mut entries: Vec<DownloadEntry> = serde_json::from_str(&raw).unwrap_or_default();
    entries.retain(|e| e.completed);
    entries
}

pub(super) fn save_entries(dir: &Path, entries: &[DownloadEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(dir.join("downloads.json"), json);
    }
}

pub(super) fn find_video_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path.file_name().and_then(|n| n.to_str()).is_some_and(is_allowed_video_file) {
                return Some(path);
            }
        } else if path.is_dir() {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        if let Ok(sub_entries) = std::fs::read_dir(sub) {
            for entry in sub_entries.flatten() {
                let path = entry.path();
                if path.is_file()
                    && path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(is_allowed_video_file)
                {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn format_eta(remaining_bytes: u64, speed_mbps: f32) -> String {
    if speed_mbps <= 0.01 || remaining_bytes == 0 {
        return "--".to_string();
    }
    match (remaining_bytes as f64 / (f64::from(speed_mbps) * 1_048_576.0)) as u64 {
        s if s >= 3600 => format!("{}h {}m", s / 3600, (s % 3600) / 60),
        s if s >= 60 => format!("{}m {}s", s / 60, s % 60),
        s => format!("{s}s"),
    }
}
