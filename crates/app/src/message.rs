use kino_core::models::SortOrder;

use crate::screen::Screen;

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Screen),
    GoBack,
    ToggleSidebar,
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
    SelectVhs(usize),
    PlayerTogglePlay,
    PlayerSeekRelative(i64),
    PlayerToggleSubMenu,
    PlayerSelectSub(Option<String>),
    CatalogUrlChanged(String),
    SubtitlesUrlChanged(String),
    TmdbKeyChanged(String),
    DownloadsDirChanged(String),
    SaveConfig,
}
