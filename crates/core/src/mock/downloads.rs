use crate::mock::fixtures::seed_downloads;
use crate::models::{DownloadItem, DownloadState, Movie, TorrentSource};
use crate::ports::DownloadService;

pub struct MockDownloadService {
    items: Vec<DownloadItem>,
    capacity_gb: f32,
}

impl Default for MockDownloadService {
    fn default() -> Self {
        Self {
            items: seed_downloads(),
            capacity_gb: 256.0,
        }
    }
}

impl DownloadService for MockDownloadService {
    fn items(&self) -> Vec<DownloadItem> {
        self.items.clone()
    }

    fn disk_usage_gb(&self) -> (f32, f32) {
        let used: f32 = self.items.iter().map(|i| i.downloaded_gb).sum();
        (used, self.capacity_gb)
    }

    fn enqueue(&mut self, movie: &Movie, source: &TorrentSource) {
        if self.items.iter().any(|i| i.movie_id == movie.id) {
            return;
        }
        let total_gb = parse_size_gb(&source.size);
        self.items.push(DownloadItem {
            movie_id: movie.id.clone(),
            title: movie.title.clone(),
            quality: source.quality.clone(),
            downloaded_gb: 0.0,
            total_gb,
            state: DownloadState::Downloading {
                speed_mbps: 12.4,
                peers: source.peers,
                eta: "14m".to_string(),
            },
        });
    }

    fn toggle_pause(&mut self, movie_id: &str) {
        let Some(item) = self.items.iter_mut().find(|i| i.movie_id == movie_id) else {
            return;
        };
        item.state = match item.state {
            DownloadState::Downloading { .. } => DownloadState::Paused,
            DownloadState::Paused => DownloadState::Downloading {
                speed_mbps: 14.2,
                peers: 48,
                eta: "11m".to_string(),
            },
            DownloadState::Completed => DownloadState::Completed,
        };
    }

    fn cancel_or_remove(&mut self, movie_id: &str) {
        self.items.retain(|i| i.movie_id != movie_id);
    }
}

fn parse_size_gb(size: &str) -> f32 {
    size.split_whitespace()
        .next()
        .and_then(|num| num.parse::<f32>().ok())
        .unwrap_or(2.0)
}
