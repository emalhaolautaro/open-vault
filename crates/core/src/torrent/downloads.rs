use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::models::{DownloadItem, DownloadState, Movie, TorrentSource};
use crate::storage::cleanup_ephemeral_streams;
use crate::torrent::download_store::{
    BYTES_PER_GB, DownloadEntry, find_video_in_dir, load_entries, parse_size_gb, save_entries,
    state_from_stats, upsert_active_entry,
};
use crate::torrent::engine::TorrentEngine;
use crate::torrent::security::{safe_delete_download_dir, sanitize_movie_id, validate_info_hash};

pub const DISK_QUOTA_GB: f32 = 50.0;

pub struct DownloadManager {
    downloads_dir: PathBuf,
    engine: Arc<TorrentEngine>,
    entries: Mutex<Vec<DownloadEntry>>,
    pending_release: Mutex<Vec<usize>>,
}

impl std::fmt::Debug for DownloadManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadManager").field("downloads_dir", &self.downloads_dir).finish_non_exhaustive()
    }
}

impl DownloadManager {
    pub async fn new(downloads_dir: PathBuf) -> Result<Self, String> {
        cleanup_ephemeral_streams();
        std::fs::create_dir_all(&downloads_dir).map_err(|e| format!("Failed to create downloads dir: {e}"))?;
        let engine = Arc::new(TorrentEngine::new(downloads_dir.clone()).await?);
        Self::with_engine(downloads_dir, engine)
    }

    pub fn with_engine(downloads_dir: PathBuf, engine: Arc<TorrentEngine>) -> Result<Self, String> {
        std::fs::create_dir_all(&downloads_dir).map_err(|e| format!("Failed to create downloads dir: {e}"))?;
        Ok(Self {
            entries: Mutex::new(load_entries(&downloads_dir)),
            downloads_dir,
            engine,
            pending_release: Mutex::new(Vec::new()),
        })
    }

    pub fn engine(&self) -> Arc<TorrentEngine> {
        Arc::clone(&self.engine)
    }

    pub async fn start_download(&self, movie: &Movie, source: &TorrentSource) -> Result<DownloadItem, String> {
        let safe_id = sanitize_movie_id(&movie.id)?;
        let clean_hash = validate_info_hash(&source.info_hash)?;
        let committed_gb = {
            let entries = self.lock_entries();
            if let Some(ex) = entries.iter().find(|e| e.movie_id == safe_id && (e.completed || e.torrent_id.is_some())) {
                return Ok(self.entry_item(ex));
            }
            entries.iter().filter(|e| e.movie_id != safe_id).map(|e| e.total_gb.max(e.downloaded_gb)).sum::<f32>()
        };
        if committed_gb >= DISK_QUOTA_GB || committed_gb + parse_size_gb(&source.size).unwrap_or(0.0) > DISK_QUOTA_GB {
            return Err(format!("Disk quota exceeded ({DISK_QUOTA_GB:.0} GB limit)"));
        }

        let target_dir = self.downloads_dir.join(&safe_id);
        let active = self.engine.add_magnet_to_dir(&safe_id, &clean_hash, &movie.title, &target_dir, true).await?;
        let actual_gb = active.total_bytes as f32 / BYTES_PER_GB;
        if committed_gb + actual_gb > DISK_QUOTA_GB {
            let _ = self.engine.delete_torrent(active.id, true).await;
            let _ = safe_delete_download_dir(&self.downloads_dir, &safe_id);
            return Err(format!("Disk quota exceeded ({:.1} / {DISK_QUOTA_GB:.0} GB)", committed_gb + actual_gb));
        }

        let mut entries = self.lock_entries();
        if let Some(ex) = entries.iter().find(|e| e.movie_id == safe_id && (e.completed || e.torrent_id.is_some())) {
            return Ok(self.entry_item(ex));
        }
        let item = upsert_active_entry(&mut entries, safe_id, clean_hash, &movie.title, &source.quality, active);
        save_entries(&self.downloads_dir, &entries)?;
        Ok(item)
    }

    pub fn snapshot_items(&self) -> Vec<DownloadItem> {
        let mut entries = self.lock_entries();
        let (mut changed, mut finished_ids) = (false, Vec::new());
        let items = entries.iter_mut().map(|e| {
            let state = if e.completed {
                DownloadState::Completed
            } else if let Some(st) = e.torrent_id.and_then(|id| self.engine.stats(id)) {
                e.downloaded_gb = st.downloaded_bytes as f32 / BYTES_PER_GB;
                if st.total_bytes > 0 { e.total_gb = st.total_bytes as f32 / BYTES_PER_GB; }
                if st.finished {
                    if let Some(id) = e.torrent_id.take() { finished_ids.push(id); }
                    e.completed = true;
                    changed = true;
                }
                state_from_stats(&st)
            } else {
                DownloadState::Paused
            };
            e.to_item(state)
        }).collect();
        if changed { let _ = save_entries(&self.downloads_dir, &entries); }
        if !finished_ids.is_empty() {
            self.pending_release.lock().unwrap_or_else(|e| e.into_inner()).extend(finished_ids);
        }
        items
    }

    pub fn take_finished_ids(&self) -> Vec<usize> {
        std::mem::take(&mut *self.pending_release.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub async fn release_torrent(&self, id: usize) {
        let _ = self.engine.delete_torrent(id, false).await;
    }

    pub fn local_video_path(&self, movie_id: &str) -> Option<PathBuf> {
        let safe_id = sanitize_movie_id(movie_id).ok()?;
        let video_file = self.lock_entries().iter().find(|e| e.movie_id == safe_id && e.completed)?.video_file.clone();
        let movie_dir = self.downloads_dir.join(&safe_id);
        if let Some(name) = video_file {
            let candidate = movie_dir.join(&name);
            if std::fs::symlink_metadata(&candidate).is_ok_and(|m| !m.file_type().is_symlink() && m.is_file()) {
                return Some(candidate);
            }
        }
        find_video_in_dir(&movie_dir)
    }

    pub fn is_downloaded(&self, movie_id: &str) -> bool { self.local_video_path(movie_id).is_some() }

    pub fn movie_dir_and_stem(&self, movie_id: &str) -> Option<(PathBuf, String)> {
        let safe_id = sanitize_movie_id(movie_id).ok()?;
        let entries = self.lock_entries();
        let entry = entries.iter().find(|e| e.movie_id == safe_id)?;
        let stem = entry.video_file.as_deref().and_then(|f| std::path::Path::new(f).file_stem())
            .and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or(&entry.movie_id).to_string();
        Some((self.downloads_dir.join(&entry.movie_id), stem))
    }

    pub async fn toggle_pause(&self, movie_id: &str) -> Result<(), String> {
        let safe_id = sanitize_movie_id(movie_id)?;
        if let Some(id) = self.torrent_id_for(&safe_id) {
            return if self.engine.stats(id).is_some_and(|s| s.paused) {
                self.engine.unpause(id).await
            } else {
                self.engine.pause(id).await
            };
        }
        let (hash, title) = {
            let entries = self.lock_entries();
            let entry = entries.iter().find(|e| e.movie_id == safe_id && !e.completed && !e.info_hash.is_empty())
                .ok_or_else(|| format!("No resumable torrent for {safe_id}"))?;
            (entry.info_hash.clone(), entry.title.clone())
        };
        let active = self.engine.add_magnet_to_dir(&safe_id, &hash, &title, &self.downloads_dir.join(&safe_id), true).await?;
        let mut entries = self.lock_entries();
        if let Some(entry) = entries.iter_mut().find(|e| e.movie_id == safe_id) {
            entry.torrent_id = Some(active.id);
            entry.video_file = Some(active.video_file_name);
            save_entries(&self.downloads_dir, &entries)?;
        }
        Ok(())
    }

    pub async fn remove_and_delete(&self, movie_id: &str) -> Result<(), String> {
        let safe_id = sanitize_movie_id(movie_id)?;
        if let Some(id) = self.torrent_id_for(&safe_id) {
            self.engine.delete_torrent(id, true).await?;
        }
        safe_delete_download_dir(&self.downloads_dir, &safe_id)?;
        let mut entries = self.lock_entries();
        entries.retain(|e| e.movie_id != safe_id);
        save_entries(&self.downloads_dir, &entries)
    }

    pub fn disk_usage_gb(&self) -> (f32, f32) { (self.lock_entries().iter().map(|e| e.downloaded_gb).sum(), DISK_QUOTA_GB) }
    pub fn has_active(&self) -> bool { self.lock_entries().iter().any(|e| e.torrent_id.is_some() && !e.completed) }
    fn lock_entries(&self) -> MutexGuard<'_, Vec<DownloadEntry>> { self.entries.lock().unwrap_or_else(|e| e.into_inner()) }
    fn torrent_id_for(&self, safe_id: &str) -> Option<usize> {
        self.lock_entries().iter().find(|e| e.movie_id == safe_id).and_then(|e| e.torrent_id)
    }

    fn entry_item(&self, entry: &DownloadEntry) -> DownloadItem {
        let state = if entry.completed {
            DownloadState::Completed
        } else {
            entry.torrent_id.and_then(|id| self.engine.stats(id)).map_or(DownloadState::Paused, |st| state_from_stats(&st))
        };
        entry.to_item(state)
    }
}
