use crate::mock::{
    MockCatalogProvider, MockDownloadService, MockLibraryStore, MockSubtitleProvider,
};
use crate::ports::{CatalogProvider, DownloadService, LibraryStore, SubtitleProvider};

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
}
