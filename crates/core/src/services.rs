use crate::mock::{
    MockCatalogProvider, MockDownloadService, MockLibraryStore, MockSubtitleProvider,
};
use crate::ports::{CatalogProvider, DownloadService, LibraryStore, SubtitleProvider};
use crate::store::JsonLibraryStore;

pub struct AppServices {
    pub catalog: Box<dyn CatalogProvider>,
    pub library: Box<dyn LibraryStore>,
    pub downloads: Box<dyn DownloadService>,
    pub subtitles: Box<dyn SubtitleProvider>,
}

impl AppServices {
    pub fn mock() -> Self {
        Self {
            catalog: Box::new(MockCatalogProvider::default()),
            library: Box::new(MockLibraryStore::default()),
            downloads: Box::new(MockDownloadService::default()),
            subtitles: Box::new(MockSubtitleProvider),
        }
    }

    pub fn live_with_fallback() -> Self {
        let library: Box<dyn LibraryStore> = match JsonLibraryStore::new() {
            Ok(store) => Box::new(store),
            Err(_) => Box::new(MockLibraryStore::default()),
        };
        Self {
            catalog: Box::new(MockCatalogProvider::default()),
            library,
            downloads: Box::new(MockDownloadService::default()),
            subtitles: Box::new(MockSubtitleProvider),
        }
    }
}
