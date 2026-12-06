use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, Session, TorrentStatsState};

use crate::torrent::magnet::build_magnet;
use crate::torrent::security::{is_allowed_video_file, sanitize_movie_id};

#[derive(Debug, Clone)]
pub struct ActiveTorrent {
    pub id: usize,
    pub movie_id: String,
    pub video_file_idx: usize,
    pub video_file_name: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct TorrentStatsSnapshot {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_mbps: f32,
    pub peers: u32,
    pub finished: bool,
    pub paused: bool,
}

/// Selects the index of the largest file whose extension passes `is_allowed_video_file`.
pub fn select_largest_video_file(files: &[(usize, &str, u64)]) -> Option<usize> {
    files
        .iter()
        .filter(|(_, name, _)| is_allowed_video_file(name))
        .max_by_key(|(_, _, size)| *size)
        .map(|(idx, _, _)| *idx)
}

pub struct TorrentEngine {
    session: Arc<Session>,
    root_dir: PathBuf,
}

impl TorrentEngine {
    pub async fn new(root_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&root_dir)
            .map_err(|e| format!("Failed to create torrent root dir: {e}"))?;
        let session = Session::new(root_dir.clone())
            .await
            .map_err(|e| format!("Failed to initialize librqbit session: {e}"))?;
        Ok(Self { session, root_dir })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub async fn add_magnet(
        &self,
        movie_id: &str,
        info_hash: &str,
        title: &str,
    ) -> Result<ActiveTorrent, String> {
        let clean_id = sanitize_movie_id(movie_id)?;
        let magnet = build_magnet(info_hash, title)?;
        let opts = AddTorrentOptions {
            paused: true,
            overwrite: true,
            sub_folder: Some(clean_id.clone()),
            ..Default::default()
        };

        let resp = self
            .session
            .add_torrent(AddTorrent::from_url(magnet), Some(opts))
            .await
            .map_err(|e| format!("Failed to add magnet: {e}"))?;

        let (id, handle) = match resp {
            AddTorrentResponse::Added(id, h) | AddTorrentResponse::AlreadyManaged(id, h) => {
                (id, h)
            }
            AddTorrentResponse::ListOnly(_) => {
                return Err("Unexpected list-only torrent response".to_string());
            }
        };

        let selected = handle
            .with_metadata(|meta| {
                let owned: Vec<(usize, String, u64)> = meta
                    .file_infos
                    .iter()
                    .enumerate()
                    .map(|(i, fi)| (i, fi.relative_filename.to_string_lossy().into_owned(), fi.len))
                    .collect();
                let refs: Vec<(usize, &str, u64)> =
                    owned.iter().map(|(i, n, l)| (*i, n.as_str(), *l)).collect();
                let best = select_largest_video_file(&refs)?;
                owned.into_iter().find(|(i, _, _)| *i == best)
            })
            .map_err(|e| format!("Failed to inspect torrent metadata: {e}"))?;

        let Some((video_file_idx, video_file_name, total_bytes)) = selected else {
            let _ = self.session.delete(TorrentIdOrHash::Id(id), true).await;
            return Err("No allowed video file found in torrent".to_string());
        };

        handle
            .wait_until_initialized()
            .await
            .map_err(|e| format!("Failed while initializing torrent: {e}"))?;

        let only = HashSet::from([video_file_idx]);
        self.session.update_only_files(&handle, &only).await.map_err(|e| e.to_string())?;
        self.session.unpause(&handle).await.map_err(|e| e.to_string())?;

        Ok(ActiveTorrent { id, movie_id: clean_id, video_file_idx, video_file_name, total_bytes })
    }

    pub fn stats(&self, id: usize) -> Option<TorrentStatsSnapshot> {
        let handle = self.session.get(TorrentIdOrHash::Id(id))?;
        let st = handle.stats();
        let (speed_mbps, peers) = st
            .live
            .as_ref()
            .map(|live| (live.download_speed.mbps as f32, live.snapshot.peer_stats.live))
            .unwrap_or((0.0, 0));
        let paused = matches!(
            st.state,
            TorrentStatsState::Paused | TorrentStatsState::Initializing { paused: true }
        );
        Some(TorrentStatsSnapshot {
            downloaded_bytes: st.progress_bytes,
            total_bytes: st.total_bytes,
            speed_mbps,
            peers,
            finished: st.finished,
            paused,
        })
    }

    pub async fn pause(&self, id: usize) -> Result<(), String> {
        let handle = self.get_handle(id)?;
        self.session
            .pause(&handle)
            .await
            .map_err(|e| format!("Failed to pause torrent {id}: {e}"))
    }

    pub async fn unpause(&self, id: usize) -> Result<(), String> {
        let handle = self.get_handle(id)?;
        self.session
            .unpause(&handle)
            .await
            .map_err(|e| format!("Failed to unpause torrent {id}: {e}"))
    }

    pub async fn delete_torrent(&self, id: usize, delete_files: bool) -> Result<(), String> {
        self.session
            .delete(TorrentIdOrHash::Id(id), delete_files)
            .await
            .map_err(|e| format!("Failed to delete torrent {id}: {e}"))
    }

    pub(crate) fn get_handle(&self, id: usize) -> Result<Arc<librqbit::ManagedTorrent>, String> {
        self.session
            .get(TorrentIdOrHash::Id(id))
            .ok_or_else(|| format!("Torrent {id} not found"))
    }
}
