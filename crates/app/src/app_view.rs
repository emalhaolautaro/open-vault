use iced::widget::{container, row, scrollable};
use iced::{Element, Length};

use crate::app::OpenVaultApp;
use crate::components::sidebar;
use crate::message::Message;
use crate::screen::Screen;
use crate::theme;
use crate::views;
use crate::views::home::HomeViewProps;
use crate::views::player::PlayerViewState;
use crate::views::search::SearchViewProps;

impl OpenVaultApp {
    pub fn view(&self) -> Element<'_, Message> {
        if self.screen == Screen::Player {
            let movie = self.selected_movie_id.as_deref().and_then(|id| self.find_movie(id));
            return views::player::view(
                &self.services,
                PlayerViewState {
                    movie: movie.as_ref(),
                    selected_quality_idx: self.selected_quality_idx,
                    playing: self.player_playing,
                    pos_secs: self.player_pos_secs,
                    sub_menu_open: self.player_sub_menu_open,
                    active_sub: self.player_active_sub.as_deref(),
                    is_fullscreen: self.is_fullscreen,
                },
            );
        }

        let nav = sidebar::view(self.screen, self.sidebar_collapsed);
        let content: Element<'_, Message> = match self.screen {
            Screen::Home => {
                let fallback = if !self.loading_catalog && self.live_movies.is_empty() {
                    self.services.catalog.trending()
                } else {
                    Vec::new()
                };
                let trending = if self.live_movies.is_empty() {
                    fallback.as_slice()
                } else {
                    self.live_movies.as_slice()
                };
                views::home::view(HomeViewProps {
                    services: &self.services,
                    featured: trending.first(),
                    trending,
                    top_rated: self.top_rated_movies.as_slice(),
                    images: &self.images,
                    search_query: &self.search_filter.query,
                    loading_catalog: self.loading_catalog,
                    catalog_notice: self.catalog_notice.as_deref(),
                })
            }
            Screen::Search => {
                let fallback = if self.has_live_search || self.loading_search {
                    Vec::new()
                } else {
                    self.services.catalog.search(&self.search_filter)
                };
                let results = if self.has_live_search || self.loading_search {
                    self.search_movies.as_slice()
                } else {
                    fallback.as_slice()
                };
                padded(views::search::view(SearchViewProps {
                    results,
                    images: &self.images,
                    filter: &self.search_filter,
                    loading: self.loading_search,
                    loading_more: self.loading_more_search,
                    can_load_more: self.has_live_search && !self.config.tmdb_api_key.trim().is_empty(),
                }))
            }
            Screen::VhsShelf => {
                padded(views::vhs_shelf::view(&self.services, &self.images, self.selected_vhs))
            }
            Screen::ContinueWatching => {
                padded(views::continue_watching::view(&self.services, &self.live_movies, &self.images))
            }
            Screen::Downloads => padded(views::downloads::view(
                &self.live_downloads,
                self.disk_usage_gb,
                self.download_notice.as_deref(),
            )),
            Screen::Settings => {
                padded(views::settings::view(&self.config, self.status_notice.as_deref()))
            }
            Screen::Detail => {
                let movie = self.selected_movie_id.as_deref().and_then(|id| self.find_movie(id));
                let is_downloaded = movie.as_ref().is_some_and(|m| {
                    self.download_manager.as_ref().is_some_and(|mgr| mgr.is_downloaded(&m.id))
                });
                views::detail::view(
                    &self.services,
                    movie.as_ref(),
                    &self.images,
                    &self.detail_subtitles,
                    self.selected_quality_idx,
                    self.loading_detail,
                    is_downloaded,
                )
            }
            Screen::Player => unreachable!("handled above"),
        };

        let main_area = container(scrollable(content))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_style);

        row![nav, main_area].width(Length::Fill).height(Length::Fill).into()
    }
}

fn padded<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content).width(Length::Fill).padding([28, 36]).into()
}
