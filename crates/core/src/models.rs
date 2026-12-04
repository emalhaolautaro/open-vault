use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TorrentSource {
    pub quality: String,
    pub torrent_type: String,
    pub size: String,
    pub seeds: u32,
    pub peers: u32,
    pub info_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub id: String,
    pub language: String,
    pub source: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movie {
    pub id: String,
    pub imdb_code: String,
    pub title: String,
    pub year: u16,
    pub rating: f32,
    pub runtime_mins: u16,
    pub director: String,
    pub genres: Vec<String>,
    pub synopsis: String,
    pub accent_rgb: [u8; 3],
    pub primary_rgb: [u8; 3],
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    #[serde(default)]
    pub logo_url: Option<String>,
    pub sources: Vec<TorrentSource>,
}

impl Movie {
    pub fn max_seeds(&self) -> u32 {
        self.sources.iter().map(|s| s.seeds).max().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchProgress {
    pub movie_id: String,
    pub title: String,
    pub position_secs: u64,
    pub duration_secs: u64,
    pub quality: String,
    pub subtitle_lang: String,
}

impl WatchProgress {
    pub fn progress_ratio(&self) -> f32 {
        if self.duration_secs == 0 {
            return 0.0;
        }
        (self.position_secs as f32 / self.duration_secs as f32).clamp(0.0, 1.0)
    }

    pub fn remaining_label(&self) -> String {
        let remaining_secs = self.duration_secs.saturating_sub(self.position_secs);
        if remaining_secs == 0 {
            return "Finalizada".to_string();
        }
        let mins = remaining_secs / 60;
        if mins == 0 {
            return "<1m restante".to_string();
        }
        if mins >= 60 {
            format!("{}h {}m restantes", mins / 60, mins % 60)
        } else {
            format!("{mins}m restantes")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DownloadState {
    Downloading {
        speed_mbps: f32,
        peers: u32,
        eta: String,
    },
    Paused,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadItem {
    pub movie_id: String,
    pub title: String,
    pub quality: String,
    pub downloaded_gb: f32,
    pub total_gb: f32,
    pub state: DownloadState,
}

impl DownloadItem {
    pub fn progress_ratio(&self) -> f32 {
        if self.total_gb <= 0.0 {
            return 0.0;
        }
        (self.downloaded_gb / self.total_gb).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SortOrder {
    #[default]
    Seeds,
    Rating,
    Year,
    Title,
}

impl SortOrder {
    pub const ALL: &'static [Self] = &[Self::Seeds, Self::Rating, Self::Year, Self::Title];
}

impl fmt::Display for SortOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Seeds => write!(f, "Más seeds"),
            Self::Rating => write!(f, "Mejor puntaje"),
            Self::Year => write!(f, "Año"),
            Self::Title => write!(f, "Título"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchFilter {
    pub query: String,
    pub genre: Option<String>,
    pub quality: Option<String>,
    pub year: Option<u16>,
    pub sort: SortOrder,
}
