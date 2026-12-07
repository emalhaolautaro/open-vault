use std::sync::Arc;

use bytes::Bytes;
use openvault_core::models::{DownloadItem, Movie, SortOrder, SubtitleTrack};
use openvault_core::torrent::DownloadManager;

use crate::screen::Screen;
use crate::tasks_stream::StreamStartedPayload;

pub type PalettePair = ([u8; 3], [u8; 3]);
pub type LoadedImage = (Bytes, Option<PalettePair>);

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Screen),
    GoBack,
    ToggleSidebar,
    ToggleFullscreen,
    OpenDetail(String),
    OpenPlayer(String),
    SelectQuality(usize),
    ToggleFavorite(String),
    StartDownload(String),
    ToggleDownloadPause(String),
    CancelDownload(String),
    RemoveProgress(String),
    ClearHistory,
    SearchChanged(String),
    GenreChanged(String),
    QualityFilterChanged(String),
    SortChanged(SortOrder),
    LoadMoreSearch,
    SelectVhs(usize),
    PlayerTogglePlay,
    PlayerSeekRelative(i64),
    PlayerToggleSubMenu,
    PlayerSelectSub(Option<String>),
    PlayerControlDone(Result<(), String>),
    CatalogUrlChanged(String),
    SubtitlesUrlChanged(String),
    TmdbKeyChanged(String),
    DownloadsDirChanged(String),
    SaveConfig,
    TestConnections,
    ConnectionsTested(String),
    CatalogLoaded(Result<(Vec<Movie>, Vec<Movie>), String>),
    SearchLoaded(Result<Vec<Movie>, String>),
    SearchMoreLoaded(Result<Vec<Movie>, String>),
    MovieDetailsLoaded(Result<(Movie, Vec<SubtitleTrack>), String>),
    DownloadManagerReady(Result<Arc<DownloadManager>, String>),
    DownloadStarted(Result<DownloadItem, String>),
    DownloadActionDone(Result<String, String>),
    DownloadsTick,
    StreamReady(Result<StreamStartedPayload, String>),
    StreamStopped,
    MpvTick,
    MpvProgress(Option<(u64, u64)>),
    ImageLoaded {
        url: String,
        result: Result<LoadedImage, String>,
        is_vhs: bool,
        movie_id: Option<String>,
    },
}
