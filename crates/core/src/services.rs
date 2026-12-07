use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::player::{
    MpvLaunchOptions, MpvSession, query_mpv_progress, seek_mpv_relative, set_mpv_paused,
    set_mpv_subtitle,
};
use crate::ports::{BoxFuture, LibraryStore, VideoBackend};
use crate::providers::build_http_client;
use crate::store::{InMemoryLibraryStore, JsonLibraryStore};

#[cfg(any(test, feature = "mock"))]
use crate::mock::{
    MockCatalogProvider, MockDownloadService, MockLibraryStore, MockSubtitleProvider,
};
#[cfg(any(test, feature = "mock"))]
use crate::ports::{CatalogProvider, DownloadService, SubtitleProvider};

pub struct AppServices {
    pub library: Box<dyn LibraryStore>,
    pub http: reqwest::Client,
}

impl AppServices {
    pub fn live_with_fallback() -> Self {
        let library: Box<dyn LibraryStore> = match JsonLibraryStore::new() {
            Ok(store) => Box::new(store),
            Err(_) => Box::new(InMemoryLibraryStore::default()),
        };
        let http = build_http_client().unwrap_or_else(|_| reqwest::Client::new());
        Self { library, http }
    }

    #[cfg(any(test, feature = "mock"))]
    pub fn mock() -> MockServices {
        MockServices::default()
    }
}

#[cfg(any(test, feature = "mock"))]
pub struct MockServices {
    pub catalog: Box<dyn CatalogProvider>,
    pub library: Box<dyn LibraryStore>,
    pub downloads: Box<dyn DownloadService>,
    pub subtitles: Box<dyn SubtitleProvider>,
}

#[cfg(any(test, feature = "mock"))]
impl Default for MockServices {
    fn default() -> Self {
        Self {
            catalog: Box::new(MockCatalogProvider::default()),
            library: Box::new(MockLibraryStore::default()),
            downloads: Box::new(MockDownloadService::default()),
            subtitles: Box::new(MockSubtitleProvider),
        }
    }
}

/// External `mpv` JSON-IPC implementation of [`VideoBackend`].
pub struct MpvVideoBackend {
    session: Mutex<MpvSession>,
    ipc_path: PathBuf,
    paused: AtomicBool,
}

impl MpvVideoBackend {
    pub fn launch(opts: &MpvLaunchOptions) -> Result<Arc<dyn VideoBackend>, String> {
        let ipc_path = opts.ipc_path.clone();
        let session = MpvSession::launch(opts)?;
        Ok(Arc::new(Self {
            session: Mutex::new(session),
            ipc_path,
            paused: AtomicBool::new(false),
        }))
    }
}

impl VideoBackend for MpvVideoBackend {
    fn is_alive(&self) -> bool {
        self.session.lock().unwrap_or_else(|e| e.into_inner()).is_running()
    }

    fn set_paused(&self, paused: bool) -> BoxFuture<'_, Result<(), String>> {
        self.paused.store(paused, Ordering::Relaxed);
        let ipc = self.ipc_path.clone();
        Box::pin(async move { set_mpv_paused(&ipc, paused).await })
    }

    fn toggle_pause(&self) -> BoxFuture<'_, Result<(), String>> {
        let next = !self.paused.fetch_xor(true, Ordering::Relaxed);
        let ipc = self.ipc_path.clone();
        Box::pin(async move { set_mpv_paused(&ipc, next).await })
    }

    fn seek_relative(&self, delta_secs: i64) -> BoxFuture<'_, Result<(), String>> {
        let ipc = self.ipc_path.clone();
        Box::pin(async move { seek_mpv_relative(&ipc, delta_secs as f64).await })
    }

    fn set_subtitle(&self, sid: Option<u32>) -> BoxFuture<'_, Result<(), String>> {
        let ipc = self.ipc_path.clone();
        Box::pin(async move { set_mpv_subtitle(&ipc, sid).await })
    }

    fn poll_progress(&self) -> BoxFuture<'_, Option<(u64, u64)>> {
        let ipc = self.ipc_path.clone();
        Box::pin(async move { query_mpv_progress(&ipc).await })
    }

    fn stop(&self) {
        self.session.lock().unwrap_or_else(|e| e.into_inner()).terminate();
    }
}
