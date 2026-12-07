use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::models::{DownloadItem, DownloadState};
use crate::storage::{SUBTITLES_DIR_NAME, atomic_write};
use crate::torrent::engine::{ActiveTorrent, TorrentStatsSnapshot};
use crate::torrent::security::{is_allowed_video_file, sanitize_movie_id};

pub(super) const BYTES_PER_GB: f32 = 1_073_741_824.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct DownloadEntry {
    pub(super) movie_id: String,
    #[serde(default)]
    pub(super) info_hash: String,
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

pub(super) fn upsert_active_entry(
    entries: &mut Vec<DownloadEntry>,
    safe_id: String,
    clean_hash: String,
    title: &str,
    quality: &str,
    active: ActiveTorrent,
) -> DownloadItem {
    let actual_gb = active.total_bytes as f32 / BYTES_PER_GB;
    let init_state = DownloadState::Downloading { speed_mbps: 0.0, peers: 0, eta: "--".into() };
    if let Some(existing) = entries.iter_mut().find(|e| e.movie_id == safe_id) {
        existing.info_hash = clean_hash;
        existing.total_gb = actual_gb;
        existing.video_file = Some(active.video_file_name);
        existing.torrent_id = Some(active.id);
        return existing.to_item(init_state);
    }
    let entry = DownloadEntry {
        movie_id: safe_id,
        info_hash: clean_hash,
        title: title.to_string(),
        quality: quality.to_string(),
        total_gb: actual_gb,
        downloaded_gb: 0.0,
        completed: false,
        video_file: Some(active.video_file_name),
        torrent_id: Some(active.id),
    };
    let item = entry.to_item(init_state);
    entries.push(entry);
    item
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

/// Loads persisted downloads (including incomplete ones so they remain visible, quota-counted, and resumable).
pub(super) fn load_entries(dir: &Path) -> Vec<DownloadEntry> {
    let Ok(raw) = std::fs::read_to_string(dir.join("downloads.json")) else {
        return Vec::new();
    };
    let mut entries: Vec<DownloadEntry> = serde_json::from_str(&raw).unwrap_or_default();
    entries.retain(|e| sanitize_movie_id(&e.movie_id).is_ok());
    entries
}

pub(super) fn save_entries(dir: &Path, entries: &[DownloadEntry]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(entries).map_err(|e| e.to_string())?;
    atomic_write(&dir.join("downloads.json"), &json, false)
}

pub(super) fn parse_size_gb(label: &str) -> Option<f32> {
    let clean = label.trim().to_ascii_uppercase();
    let (num_str, factor) = if let Some(v) = clean.strip_suffix("GB").or_else(|| clean.strip_suffix("GIB")) {
        (v.trim(), 1.0_f32)
    } else {
        let v = clean.strip_suffix("MB").or_else(|| clean.strip_suffix("MIB"))?;
        (v.trim(), 1.0 / 1024.0)
    };
    num_str.replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0).map(|v| v * factor)
}

pub(super) fn find_video_in_dir(dir: &Path) -> Option<PathBuf> {
    let meta = std::fs::symlink_metadata(dir).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return None;
    }
    let mut subdirs = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() { continue; }
        let path = entry.path();
        if ft.is_file() && path.file_name().and_then(|n| n.to_str()).is_some_and(is_allowed_video_file) {
            return Some(path);
        } else if ft.is_dir() && entry.file_name() != OsStr::new(SUBTITLES_DIR_NAME) {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        let Ok(sub_entries) = std::fs::read_dir(sub) else { continue };
        for entry in sub_entries.flatten() {
            if let Ok(ft) = entry.file_type()
                && !ft.is_symlink()
                && ft.is_file()
                && entry.path().file_name().and_then(|n| n.to_str()).is_some_and(is_allowed_video_file)
            {
                return Some(entry.path());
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
