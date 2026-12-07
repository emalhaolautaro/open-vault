use std::path::{Path, PathBuf};
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, Session, SessionOptions, TorrentStatsState,
};

use crate::torrent::magnet::build_magnet;
use crate::torrent::security::{
    is_allowed_video_file, is_safe_relative_torrent_path, sanitize_movie_id,
};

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

/// Selects the index of the largest file whose path is safe and extension passes `is_allowed_video_file`.
pub fn select_largest_video_file(files: &[(usize, &str, u64)]) -> Option<usize> {
    files
        .iter()
        .filter(|(_, name, _)| {
            is_safe_relative_torrent_path(Path::new(name)) && is_allowed_video_file(name)
        })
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
        let opts = SessionOptions {
            peer_limit: Some(64),
            concurrent_init_limit: Some(2),
            disable_upload: true,
            fastresume: true,
            disable_local_service_discovery: true,
            ..Default::default()
        };
        let session = Session::new_with_opts(root_dir.clone(), opts)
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
        let target_dir = self.root_dir.join(&clean_id);
        self.add_magnet_to_dir(&clean_id, info_hash, title, &target_dir, true).await
    }

    /// Two-phase torrent add: resolves metadata with `list_only: true` first, validates paths and
    /// selects ONLY the largest allowed video file, then adds with `only_files` so unselected
    /// files are NEVER created or preallocated on disk.
    pub async fn add_magnet_to_dir(
        &self,
        movie_id: &str,
        info_hash: &str,
        title: &str,
        output_dir: &Path,
        overwrite: bool,
    ) -> Result<ActiveTorrent, String> {
        let clean_id = sanitize_movie_id(movie_id)?;
        let magnet = build_magnet(info_hash, title)?;
        std::fs::create_dir_all(output_dir)
            .map_err(|e| format!("Failed to create torrent output dir: {e}"))?;
        let output_folder = output_dir.to_string_lossy().into_owned();

        let list_opts = AddTorrentOptions {
            list_only: true,
            output_folder: Some(output_folder.clone()),
            ..Default::default()
        };
        let AddTorrentResponse::ListOnly(list_resp) = self
            .session
            .add_torrent(AddTorrent::from_url(magnet), Some(list_opts))
            .await
            .map_err(|e| format!("Failed to resolve torrent metadata: {e}"))?
        else {
            return Err("Expected list-only torrent response".to_string());
        };

        let mut owned: Vec<(usize, String, u64)> = Vec::new();
        for (idx, fd) in list_resp.info.iter_file_details().enumerate() {
            let pb = fd.filename.to_pathbuf();
            if is_safe_relative_torrent_path(&pb) {
                owned.push((idx, pb.to_string_lossy().into_owned(), fd.len));
            }
        }
        let refs: Vec<(usize, &str, u64)> = owned.iter().map(|(i, n, l)| (*i, n.as_str(), *l)).collect();
        let best_idx = select_largest_video_file(&refs)
            .ok_or_else(|| "No allowed video file found in torrent".to_string())?;
        let (video_file_idx, video_file_name, total_bytes) = owned
            .into_iter()
            .find(|(i, _, _)| *i == best_idx)
            .ok_or_else(|| "Selected video file index missing".to_string())?;

        let add_opts = AddTorrentOptions {
            only_files: Some(vec![video_file_idx]),
            overwrite,
            output_folder: Some(output_folder),
            initial_peers: Some(list_resp.seen_peers),
            ..Default::default()
        };
        let resp = self
            .session
            .add_torrent(AddTorrent::from_bytes(list_resp.torrent_bytes), Some(add_opts))
            .await
            .map_err(|e| format!("Failed to add selected torrent file: {e}"))?;
        let (id, handle) = match resp {
            AddTorrentResponse::Added(id, h) | AddTorrentResponse::AlreadyManaged(id, h) => (id, h),
            AddTorrentResponse::ListOnly(_) => return Err("Unexpected list-only response".into()),
        };
        handle.wait_until_initialized().await.map_err(|e| format!("Failed initializing torrent: {e}"))?;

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
        self.session.pause(&handle).await.map_err(|e| format!("Failed to pause torrent {id}: {e}"))
    }

    pub async fn unpause(&self, id: usize) -> Result<(), String> {
        let handle = self.get_handle(id)?;
        self.session.unpause(&handle).await.map_err(|e| format!("Failed to unpause torrent {id}: {e}"))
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
