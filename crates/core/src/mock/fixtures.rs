use crate::models::{DownloadItem, DownloadState, SubtitleTrack, WatchProgress};

pub(super) fn seed_watch_progress() -> Vec<WatchProgress> {
    vec![
        WatchProgress {
            movie_id: "dune-2".to_string(),
            title: "Dune: Parte Dos".to_string(),
            position_secs: 5400,
            duration_secs: 9960,
            quality: "2160p 4K".to_string(),
            subtitle_lang: "Español (Latino)".to_string(),
        },
        WatchProgress {
            movie_id: "blade-runner-2049".to_string(),
            title: "Blade Runner 2049".to_string(),
            position_secs: 7680,
            duration_secs: 9840,
            quality: "1080p".to_string(),
            subtitle_lang: "Español (España)".to_string(),
        },
        WatchProgress {
            movie_id: "interstellar".to_string(),
            title: "Interstellar".to_string(),
            position_secs: 2820,
            duration_secs: 10140,
            quality: "1080p".to_string(),
            subtitle_lang: "English (CC)".to_string(),
        },
    ]
}

pub(super) fn seed_downloads() -> Vec<DownloadItem> {
    vec![
        DownloadItem {
            movie_id: "dune-2".to_string(),
            title: "Dune: Parte Dos".to_string(),
            quality: "2160p 4K".to_string(),
            downloaded_gb: 9.8,
            total_gb: 14.2,
            state: DownloadState::Downloading {
                speed_mbps: 18.6,
                peers: 74,
                eta: "4m 10s".to_string(),
            },
        },
        DownloadItem {
            movie_id: "oppenheimer".to_string(),
            title: "Oppenheimer".to_string(),
            quality: "1080p".to_string(),
            downloaded_gb: 1.4,
            total_gb: 2.6,
            state: DownloadState::Paused,
        },
        DownloadItem {
            movie_id: "parasite".to_string(),
            title: "Parásitos".to_string(),
            quality: "1080p".to_string(),
            downloaded_gb: 2.6,
            total_gb: 2.6,
            state: DownloadState::Completed,
        },
    ]
}

pub(super) fn seed_subtitles(imdb_code: &str) -> Vec<SubtitleTrack> {
    vec![
        SubtitleTrack {
            id: format!("{imdb_code}-es-la"),
            language: "Español (Latino)".to_string(),
            source: "YIFY Subtitles".to_string(),
            active: true,
        },
        SubtitleTrack {
            id: format!("{imdb_code}-es-es"),
            language: "Español (España)".to_string(),
            source: "OpenSubtitles".to_string(),
            active: false,
        },
        SubtitleTrack {
            id: format!("{imdb_code}-en-cc"),
            language: "English (CC)".to_string(),
            source: "OpenSubtitles".to_string(),
            active: false,
        },
        SubtitleTrack {
            id: format!("{imdb_code}-pt-br"),
            language: "Português (BR)".to_string(),
            source: "YIFY Subtitles".to_string(),
            active: false,
        },
    ]
}
