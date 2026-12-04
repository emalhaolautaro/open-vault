use iced::widget::{container, row, scrollable};
use iced::{Element, Length, Task};
use kino_core::config::AppConfig;
use kino_core::models::SearchFilter;
use kino_core::services::AppServices;

use crate::components::sidebar;
use crate::message::Message;
use crate::screen::Screen;
use crate::theme;
use crate::views;
use crate::views::player::PlayerViewState;

pub struct KinoApp {
    services: AppServices,
    screen: Screen,
    previous_screen: Screen,
    sidebar_collapsed: bool,
    selected_movie_id: Option<String>,
    selected_quality_idx: usize,
    search_filter: SearchFilter,
    selected_vhs: usize,
    player_playing: bool,
    player_pos_secs: u64,
    player_sub_menu_open: bool,
    player_active_sub: Option<String>,
    config: AppConfig,
    status_notice: Option<String>,
}

impl KinoApp {
    pub fn new(services: AppServices) -> Self {
        Self {
            services,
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
            config: AppConfig::load(),
            status_notice: None,
        }
    }

    pub fn title(&self) -> String {
        format!("ØPΞN VΛULT — {}", self.screen.title())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(screen) => {
                self.previous_screen = self.screen;
                self.screen = screen;
                self.status_notice = None;
            }
            Message::GoBack => {
                let target = if self.previous_screen == self.screen {
                    Screen::Home
                } else {
                    self.previous_screen
                };
                self.screen = target;
                self.player_sub_menu_open = false;
            }
            Message::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Message::OpenDetail(id) => {
                if self.screen != Screen::Detail {
                    self.previous_screen = self.screen;
                }
                self.selected_movie_id = Some(id);
                self.selected_quality_idx = 0;
                self.screen = Screen::Detail;
            }
            Message::OpenPlayer(id) => self.open_player(id),
            Message::SelectQuality(idx) => self.selected_quality_idx = idx,
            Message::ToggleFavorite(id) => {
                if let Some(movie) = self.services.catalog.get_by_id(&id) {
                    self.services.library.toggle_favorite(movie);
                }
            }
            Message::StartDownload(id) => {
                if let Some(movie) = self.services.catalog.get_by_id(&id)
                    && let Some(source) = movie
                        .sources
                        .get(self.selected_quality_idx)
                        .or_else(|| movie.sources.first())
                {
                    self.services.downloads.enqueue(&movie, source);
                    self.previous_screen = self.screen;
                    self.screen = Screen::Downloads;
                }
            }
            Message::ToggleDownloadPause(id) => self.services.downloads.toggle_pause(&id),
            Message::CancelDownload(id) => self.services.downloads.cancel_or_remove(&id),
            Message::RemoveProgress(id) => self.services.library.remove_progress(&id),
            Message::ClearHistory => self.services.library.clear_history(),
            Message::SearchChanged(q) => self.search_filter.query = q,
            Message::GenreChanged(g) => {
                self.search_filter.genre = if g == "Todos" { None } else { Some(g) };
            }
            Message::QualityFilterChanged(q) => {
                self.search_filter.quality = if q == "Todas" { None } else { Some(q) };
            }
            Message::SortChanged(sort) => self.search_filter.sort = sort,
            Message::SelectVhs(idx) => self.selected_vhs = idx,
            Message::PlayerTogglePlay => self.player_playing = !self.player_playing,
            Message::PlayerSeekRelative(delta) => self.seek_relative(delta),
            Message::PlayerToggleSubMenu => {
                self.player_sub_menu_open = !self.player_sub_menu_open;
            }
            Message::PlayerSelectSub(sub) => {
                self.player_active_sub = sub;
                self.player_sub_menu_open = false;
            }
            Message::CatalogUrlChanged(v) => self.config.catalog_api_url = v,
            Message::SubtitlesUrlChanged(v) => self.config.subtitles_api_url = v,
            Message::TmdbKeyChanged(v) => self.config.tmdb_api_key = v,
            Message::DownloadsDirChanged(v) => self.config.downloads_dir = v,
            Message::SaveConfig => match self.config.save() {
                Ok(()) => self.status_notice = Some("Ajustes guardados en disco.".to_string()),
                Err(e) => self.status_notice = Some(format!("Error al guardar: {e}")),
            },
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.screen == Screen::Player {
            return views::player::view(
                &self.services,
                PlayerViewState {
                    movie_id: self.selected_movie_id.as_deref(),
                    selected_quality_idx: self.selected_quality_idx,
                    playing: self.player_playing,
                    pos_secs: self.player_pos_secs,
                    sub_menu_open: self.player_sub_menu_open,
                    active_sub: self.player_active_sub.as_deref(),
                },
            );
        }

        let nav = sidebar::view(self.screen, self.sidebar_collapsed);
        let content: Element<'_, Message> = match self.screen {
            Screen::Home => views::home::view(&self.services, &self.search_filter.query),
            Screen::Search => padded(views::search::view(&self.services, &self.search_filter)),
            Screen::VhsShelf => padded(views::vhs_shelf::view(&self.services, self.selected_vhs)),
            Screen::ContinueWatching => padded(views::continue_watching::view(&self.services)),
            Screen::Downloads => padded(views::downloads::view(&self.services)),
            Screen::Settings => {
                padded(views::settings::view(&self.config, self.status_notice.as_deref()))
            }
            Screen::Detail => views::detail::view(
                &self.services,
                self.selected_movie_id.as_deref(),
                self.selected_quality_idx,
            ),
            Screen::Player => unreachable!("handled above"),
        };

        let main_area = container(scrollable(content))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_style);

        row![nav, main_area]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn open_player(&mut self, id: String) {
        if self.screen != Screen::Player {
            self.previous_screen = self.screen;
        }
        self.player_pos_secs = self
            .services
            .library
            .continue_watching()
            .into_iter()
            .find(|p| p.movie_id == id)
            .map(|p| p.position_secs)
            .unwrap_or(0);

        self.player_active_sub = self.services.catalog.get_by_id(&id).and_then(|movie| {
            self.services
                .subtitles
                .available_for(&movie.imdb_code)
                .into_iter()
                .find(|t| t.active)
                .map(|t| t.id)
        });

        self.selected_movie_id = Some(id);
        self.player_playing = true;
        self.player_sub_menu_open = false;
        self.screen = Screen::Player;
    }

    fn seek_relative(&mut self, delta: i64) {
        let max_secs = self
            .selected_movie_id
            .as_deref()
            .and_then(|id| self.services.catalog.get_by_id(id))
            .map(|m| u64::from(m.runtime_mins).saturating_mul(60))
            .unwrap_or(7200);

        let next = if delta >= 0 {
            self.player_pos_secs.saturating_add(delta as u64)
        } else {
            self.player_pos_secs.saturating_sub(delta.unsigned_abs())
        };
        self.player_pos_secs = next.min(max_secs);
    }
}

fn padded<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding([28, 36])
        .into()
}
