use std::path::PathBuf;
use std::time::Duration;

use iced::{Subscription, Task};
use openvault_core::config::AppConfig;
use openvault_core::services::AppServices;
use openvault_core::storage::SessionDir;

use crate::app_catalog::CatalogState;
use crate::app_downloads::DownloadsState;
use crate::app_player::PlaybackState;
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::screen::Screen;
use crate::shell::ShellState;
use crate::{tasks, tasks_downloads};

pub struct OpenVaultApp {
    pub(crate) services: AppServices,
    pub(crate) session_dir: Option<SessionDir>,
    pub(crate) images: ImageStore,
    pub(crate) shell: ShellState,
    pub(crate) catalog: CatalogState,
    pub(crate) downloads: DownloadsState,
    pub(crate) playback: PlaybackState,
    pub(crate) config: AppConfig,
}

impl OpenVaultApp {
    pub fn boot(services: AppServices) -> (Self, Task<Message>) {
        let session_dir = SessionDir::new().ok();
        let config = AppConfig::load();
        let mut images = ImageStore::new(services.http.clone(), &config.catalog_api_url);

        let catalog_task = tasks::fetch_catalog(services.http.clone(), config.tmdb_api_key.clone());
        let vhs_task = images.enqueue_vhs_favorites(services.library.favorites());
        let dl_task = tasks_downloads::init_download_manager(PathBuf::from(&config.downloads_dir));

        let app = Self {
            services,
            session_dir,
            images,
            shell: ShellState::default(),
            catalog: CatalogState::new_loading(),
            downloads: DownloadsState::default(),
            playback: PlaybackState::default(),
            config,
        };
        (app, Task::batch([catalog_task, vhs_task, dl_task]))
    }

    pub fn title(&self) -> String {
        format!("ØPΞN VΛULT — {}", self.shell.screen().title())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F11),
                ..
            }) => Some(Message::ToggleFullscreen),
            _ => None,
        });
        let mut subs = vec![keys];
        if self.downloads.has_active() {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::DownloadsTick));
        }
        if self.playback.is_active() {
            subs.push(iced::time::every(Duration::from_secs(2)).map(|_| Message::MpvTick));
        }
        Subscription::batch(subs)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(screen) => return self.navigate(screen),
            Message::GoBack => return self.go_back(),
            Message::ToggleSidebar => self.shell.toggle_sidebar(),
            Message::ToggleFullscreen => return self.shell.toggle_fullscreen(),
            Message::OpenDetail(id) => return self.open_detail(id),
            Message::OpenPlayer(id) => return self.open_player(id),
            Message::SelectQuality(idx) => self.catalog.select_quality(idx),
            Message::ToggleFavorite(id) => return self.toggle_favorite(&id),
            Message::StartDownload(id) => return self.start_download(&id),
            Message::ToggleDownloadPause(id) => return self.downloads.toggle_pause(id),
            Message::CancelDownload(id) => return self.downloads.remove(id),
            Message::RemoveProgress(id) => self.services.library.remove_progress(&id),
            Message::ClearHistory => self.services.library.clear_history(),
            Message::SearchChanged(q) => {
                return self.catalog.on_query_changed(q, &self.services.http, &self.config.tmdb_api_key);
            }
            Message::GenreChanged(g) => {
                return self.catalog.on_genre_changed(g, &self.services.http, &self.config.tmdb_api_key);
            }
            Message::QualityFilterChanged(q) => {
                return self.catalog.on_quality_changed(q, &self.services.http, &self.config.tmdb_api_key);
            }
            Message::SortChanged(sort) => {
                return self.catalog.on_sort_changed(sort, &self.services.http, &self.config.tmdb_api_key);
            }
            Message::LoadMoreSearch => {
                return self.catalog.load_more(&self.services.http, &self.config.tmdb_api_key);
            }
            Message::SelectVhs(idx) => self.shell.select_vhs(idx),
            Message::PlayerTogglePlay => return self.playback.toggle_play(&mut *self.services.library),
            Message::PlayerSeekRelative(delta) => {
                let est = self.catalog.selected_movie_id()
                    .and_then(|id| self.find_movie(id))
                    .map_or(7200, |m| u64::from(m.runtime_mins).saturating_mul(60));
                return self.playback.seek_relative(delta, est);
            }
            Message::PlayerToggleSubMenu => self.playback.toggle_sub_menu(),
            Message::PlayerSelectSub(sub) => return self.playback.select_subtitle(sub),
            Message::PlayerControlDone(res) => self.playback.on_control_done(res),
            Message::CatalogUrlChanged(v) => self.config.catalog_api_url = v,
            Message::SubtitlesUrlChanged(v) => self.config.subtitles_api_url = v,
            Message::TmdbKeyChanged(v) => self.config.tmdb_api_key = v,
            Message::DownloadsDirChanged(v) => self.config.downloads_dir = v,
            Message::SaveConfig => return self.save_config(),
            Message::TestConnections => return self.test_connections(),
            Message::ConnectionsTested(msg) => self.shell.set_status_notice(Some(msg)),
            Message::CatalogLoaded(result) => {
                let (notice, task) = self.catalog.on_catalog_loaded(
                    result,
                    &self.config.tmdb_api_key,
                    self.shell.screen(),
                    &mut self.images,
                );
                if notice.is_some() {
                    self.shell.set_status_notice(notice);
                }
                return task;
            }
            Message::SearchLoaded(res) => return self.catalog.on_search_loaded(res, &mut self.images),
            Message::SearchMoreLoaded(res) => {
                return self.catalog.on_search_more_loaded(res, &mut self.images);
            }
            Message::MovieDetailsLoaded(res) => {
                if let Some(id) = self.catalog.on_details_loaded(res) {
                    return self.enqueue_movie_media(&id);
                }
            }
            Message::DownloadManagerReady(res) => self.downloads.on_ready(res),
            Message::DownloadStarted(res) => {
                let imdb = res.as_ref().ok()
                    .and_then(|item| self.find_movie(&item.movie_id))
                    .map(|m| m.imdb_code.clone());
                return self.downloads.on_started(
                    res,
                    &self.services.http,
                    &self.config.subtitles_api_url,
                    imdb,
                );
            }
            Message::DownloadActionDone(res) => return self.downloads.on_action_done(res),
            Message::DownloadsTick => return self.downloads.refresh_snapshot(),
            Message::StreamReady(res) => return self.playback.on_stream_ready(res, self.mpv_ipc_path()),
            Message::StreamStopped => {}
            Message::MpvTick => {
                let (task, ended) = self.playback.on_tick(&mut *self.services.library);
                if ended && self.shell.screen() == Screen::Player {
                    self.shell.go_back();
                }
                return task;
            }
            Message::MpvProgress(progress) => {
                self.playback.on_progress(progress, &mut *self.services.library);
            }
            Message::ImageLoaded { url, result, is_vhs, movie_id } => {
                self.on_image_loaded(url, result, is_vhs, movie_id);
            }
        }
        Task::none()
    }
}
