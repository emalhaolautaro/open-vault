use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use openvault_core::HttpClient;
use openvault_core::models::{Movie, TorrentSource};
use openvault_core::subtitles::MAX_SUBTITLE_LANGUAGES;
use openvault_core::subtitles::batch::download_all_for_movie_with_client;
use openvault_core::torrent::DownloadManager;

use crate::message::Message;

pub fn init_download_manager(dir: PathBuf) -> Task<Message> {
    Task::perform(
        async move { DownloadManager::new(dir).await.map(Arc::new) },
        Message::DownloadManagerReady,
    )
}

pub fn start_download(
    mgr: Arc<DownloadManager>,
    movie: Movie,
    source: TorrentSource,
) -> Task<Message> {
    Task::perform(
        async move { mgr.start_download(&movie, &source).await },
        Message::DownloadStarted,
    )
}

pub fn toggle_pause(mgr: Arc<DownloadManager>, movie_id: String) -> Task<Message> {
    Task::perform(
        async move { mgr.toggle_pause(&movie_id).await.map(|()| movie_id) },
        Message::DownloadActionDone,
    )
}

pub fn remove_download(mgr: Arc<DownloadManager>, movie_id: String) -> Task<Message> {
    Task::perform(
        async move { mgr.remove_and_delete(&movie_id).await.map(|()| movie_id) },
        Message::DownloadActionDone,
    )
}

pub fn release_torrent(mgr: Arc<DownloadManager>, id: usize) -> Task<Message> {
    Task::future(async move {
        mgr.release_torrent(id).await;
    })
    .discard()
}

pub fn download_movie_subtitles(
    http: HttpClient,
    base_url: String,
    imdb_code: String,
    target_dir: PathBuf,
    video_stem: String,
) -> Task<Message> {
    Task::perform(
        async move {
            download_all_for_movie_with_client(
                &http,
                &base_url,
                &imdb_code,
                &target_dir,
                &video_stem,
                MAX_SUBTITLE_LANGUAGES,
            )
            .await
            .map(|count| format!("Subtítulos descargados ({count} idiomas)"))
        },
        Message::DownloadActionDone,
    )
}
