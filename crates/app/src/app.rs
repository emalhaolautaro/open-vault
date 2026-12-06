use iced::{Subscription, Task};
use openvault_core::config::AppConfig;
use openvault_core::models::{Movie, SearchFilter};
use openvault_core::services::AppServices;
use openvault_core::storage::SessionDir;

use crate::image_store::ImageStore;
use crate::message::Message;
use crate::screen::Screen;
use crate::tasks;

pub struct OpenVaultApp {
    pub(crate) services: AppServices,
    pub(crate) _session_dir: Option<SessionDir>,
    pub(crate) images: ImageStore,
    pub(crate) live_movies: Vec<Movie>,
    pub(crate) top_rated_movies: Vec<Movie>,
    pub(crate) search_movies: Vec<Movie>,
    pub(crate) has_live_search: bool,
    pub(crate) loading_catalog: bool,
    pub(crate) loading_search: bool,
    pub(crate) loading_more_search: bool,
    pub(crate) loading_detail: bool,
    pub(crate) search_page: u32,
    pub(crate) is_fullscreen: bool,
    pub(crate) catalog_notice: Option<String>,
    pub(crate) screen: Screen,
    pub(crate) previous_screen: Screen,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) selected_movie_id: Option<String>,
    pub(crate) selected_quality_idx: usize,
    pub(crate) search_filter: SearchFilter,
    pub(crate) selected_vhs: usize,
    pub(crate) player_playing: bool,
    pub(crate) player_pos_secs: u64,
    pub(crate) player_sub_menu_open: bool,
    pub(crate) player_active_sub: Option<String>,
    pub(crate) config: AppConfig,
    pub(crate) status_notice: Option<String>,
}

impl OpenVaultApp {
    pub fn boot(services: AppServices) -> (Self, Task<Message>) {
        let session_dir = SessionDir::new().ok();
        let mut images = ImageStore::new(session_dir.as_ref());
        let config = AppConfig::load();
        let favorites = services.library.favorites();

        let catalog_task = tasks::fetch_catalog(config.tmdb_api_key.clone());
        let vhs_task = images.enqueue_vhs_favorites(&favorites);

        let app = Self {
            services,
            _session_dir: session_dir,
            images,
            live_movies: Vec::new(),
            top_rated_movies: Vec::new(),
            search_movies: Vec::new(),
            has_live_search: false,
            loading_catalog: true,
            loading_search: false,
            loading_more_search: false,
            loading_detail: false,
            search_page: 1,
            is_fullscreen: false,
            catalog_notice: None,
            screen: Screen::Home,
            previous_screen: Screen::Home,
            sidebar_collapsed: false,
            selected_movie_id: None,
            selected_quality_idx: 0,
            search_filter: SearchFilter::default(),
            selected_vhs: 0,
            player_playing: true,
            player_pos_secs: 0,
            player_sub_menu_open: false,
            player_active_sub: None,
            config,
            status_notice: None,
        };
        (app, Task::batch([catalog_task, vhs_task]))
    }

    pub fn title(&self) -> String {
        format!("ØPΞN VΛULT — {}", self.screen.title())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::F11),
                ..
            }) => Some(Message::ToggleFullscreen),
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(screen) => {
                self.previous_screen = self.screen;
                self.screen = screen;
                self.status_notice = None;
                return self.ensure_screen_images();
            }
            Message::GoBack => {
                self.screen = if self.previous_screen == self.screen {
                    Screen::Home
                } else {
                    self.previous_screen
                };
                self.player_sub_menu_open = false;
                return self.ensure_screen_images();
            }
            Message::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Message::ToggleFullscreen => {
                self.is_fullscreen = !self.is_fullscreen;
                let next = self.is_fullscreen;
                return iced::window::oldest().and_then(move |id| {
                    iced::window::set_mode(
                        id,
                        if next {
                            iced::window::Mode::Fullscreen
                        } else {
                            iced::window::Mode::Windowed
                        },
                    )
                });
            }
            Message::OpenDetail(id) => return self.open_detail(id),
            Message::OpenPlayer(id) => self.open_player(id),
            Message::SelectQuality(idx) => self.selected_quality_idx = idx,
            Message::ToggleFavorite(id) => return self.toggle_favorite(&id),
            Message::StartDownload(id) => self.start_download(&id),
            Message::ToggleDownloadPause(id) => self.services.downloads.toggle_pause(&id),
            Message::CancelDownload(id) => self.services.downloads.cancel_or_remove(&id),
            Message::RemoveProgress(id) => self.services.library.remove_progress(&id),
            Message::ClearHistory => self.services.library.clear_history(),
            Message::SearchChanged(q) => {
                self.search_filter.query = q;
                return self.trigger_search();
            }
            Message::GenreChanged(g) => {
                self.search_filter.genre = if g == "Todos" { None } else { Some(g) };
                return self.trigger_search();
            }
            Message::QualityFilterChanged(q) => {
                self.search_filter.quality = if q == "Todas" { None } else { Some(q) };
                return self.trigger_search();
            }
            Message::SortChanged(sort) => {
                self.search_filter.sort = sort;
                return self.trigger_search();
            }
            Message::LoadMoreSearch => return self.load_more_search(),
            Message::SelectVhs(idx) => self.selected_vhs = idx,
            Message::PlayerTogglePlay => self.player_playing = !self.player_playing,
            Message::PlayerSeekRelative(delta) => self.seek_relative(delta),
            Message::PlayerToggleSubMenu => self.player_sub_menu_open = !self.player_sub_menu_open,
            Message::PlayerSelectSub(sub) => {
                self.player_active_sub = sub;
                self.player_sub_menu_open = false;
            }
            Message::CatalogUrlChanged(v) => self.config.catalog_api_url = v,
            Message::SubtitlesUrlChanged(v) => self.config.subtitles_api_url = v,
            Message::TmdbKeyChanged(v) => self.config.tmdb_api_key = v,
            Message::DownloadsDirChanged(v) => self.config.downloads_dir = v,
            Message::SaveConfig => return self.save_config(),
            Message::TestConnections => {
                self.status_notice = Some("Probando conexión...".to_string());
                return tasks::test_connections(
                    self.config.tmdb_api_key.clone(),
                    self.config.catalog_api_url.clone(),
                );
            }
            Message::ConnectionsTested(msg) => self.status_notice = Some(msg),
            Message::CatalogLoaded(result) => return self.on_catalog_loaded(result),
            Message::SearchLoaded(result) => return self.on_search_loaded(result),
            Message::SearchMoreLoaded(result) => return self.on_search_more_loaded(result),
            Message::MovieDetailsLoaded(result) => return self.on_movie_details_loaded(result),
            Message::ImageLoaded { url, bytes, is_vhs, movie_id } => {
                if let Some((primary, accent)) =
                    self.images.on_loaded(url, bytes, is_vhs, movie_id.as_deref())
                    && let Some(id) = movie_id
                {
                    self.apply_palette(&id, primary, accent);
                }
            }
        }
        Task::none()
    }
}
