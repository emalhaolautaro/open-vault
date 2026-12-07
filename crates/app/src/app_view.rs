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
        if self.shell.screen() == Screen::Player {
            let movie = self.catalog.selected_movie_id().and_then(|id| self.find_movie(id));
            return views::player::view(PlayerViewState {
                movie,
                selected_quality_idx: self.catalog.selected_quality_idx(),
                playing: self.playback.playing(),
                pos_secs: self.playback.pos_secs(),
                duration_secs: self.playback.duration_secs(),
                sub_menu_open: self.playback.sub_menu_open(),
                active_sub: self.playback.active_sub_id(),
                subtitles: self.playback.subtitles(),
                notice: self.playback.notice(),
                is_fullscreen: self.shell.is_fullscreen(),
            });
        }

        let nav = sidebar::view(self.shell.screen(), self.shell.sidebar_collapsed());
        let content: Element<'_, Message> = match self.shell.screen() {
            Screen::Home => views::home::view(HomeViewProps {
                services: &self.services,
                store: self.catalog.store(),
                images: &self.images,
                search_query: &self.catalog.filter().query,
                loading_catalog: self.catalog.loading_catalog(),
                catalog_notice: self.catalog.catalog_notice(),
            }),
            Screen::Search => padded(views::search::view(SearchViewProps {
                store: self.catalog.store(),
                images: &self.images,
                filter: self.catalog.filter(),
                loading: self.catalog.loading_search(),
                loading_more: self.catalog.loading_more_search(),
                can_load_more: self.catalog.has_live_search()
                    && !self.config.tmdb_api_key.trim().is_empty(),
            })),
            Screen::VhsShelf => padded(views::vhs_shelf::view(
                &self.services,
                &self.images,
                self.shell.selected_vhs(),
            )),
            Screen::ContinueWatching => padded(views::continue_watching::view(
                &self.services,
                self.catalog.store(),
                &self.images,
            )),
            Screen::Downloads => padded(views::downloads::view(
                self.downloads.items(),
                self.downloads.disk_usage_gb(),
                self.downloads.notice(),
            )),
            Screen::Settings => {
                padded(views::settings::view(&self.config, self.shell.status_notice()))
            }
            Screen::Detail => {
                let movie = self.catalog.selected_movie_id().and_then(|id| self.find_movie(id));
                let is_downloaded = movie.is_some_and(|m| self.downloads.is_downloaded(&m.id));
                views::detail::view(
                    &self.services,
                    movie,
                    &self.images,
                    self.catalog.detail_subtitles(),
                    self.catalog.selected_quality_idx(),
                    self.catalog.loading_detail(),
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
