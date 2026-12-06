mod hero;
mod skeleton;

use iced::widget::{Row, Space, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length, Padding};
use openvault_core::models::Movie;
use openvault_core::services::AppServices;

use crate::components::cards::{movie_card, progress_movie_card};
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::theme;

pub(super) const DEFAULT_PRIMARY: [u8; 3] = [34, 42, 62];
pub(super) const DEFAULT_ACCENT: [u8; 3] = [138, 43, 226];

pub struct HomeViewProps<'a> {
    pub services: &'a AppServices,
    pub featured: Option<&'a Movie>,
    pub trending: &'a [Movie],
    pub top_rated: &'a [Movie],
    pub images: &'a ImageStore,
    pub search_query: &'a str,
    pub loading_catalog: bool,
    pub catalog_notice: Option<&'a str>,
}

pub fn view(props: HomeViewProps<'_>) -> Element<'static, Message> {
    let hero_url = props
        .featured
        .and_then(|m| m.backdrop_url.as_deref().or(m.poster_url.as_deref()));
    let hero_loading = hero_url.is_some_and(|url| {
        props.images.handle_for(Some(url)).is_none() && props.images.is_inflight(Some(url))
    });

    if (props.loading_catalog && props.trending.is_empty()) || hero_loading {
        return skeleton::loading_home_skeleton(props.search_query);
    }

    let hero_section: Element<'static, Message> = match props.featured {
        Some(movie) => {
            let is_fav = props.services.library.is_favorite(&movie.id);
            let backdrop = props
                .images
                .handle_for(movie.backdrop_url.as_deref())
                .or_else(|| props.images.handle_for(movie.poster_url.as_deref()));
            hero::hero_banner(movie, is_fav, props.search_query, backdrop)
        }
        None => container(text("Sin película destacada").color(theme::TEXT_SECONDARY))
            .width(Length::Fill)
            .padding(36)
            .style(theme::surface_clean_style)
            .into(),
    };

    let continue_items = props.services.library.continue_watching();
    let continue_section: Element<'static, Message> = if continue_items.is_empty() {
        container(
            text("Todavía no empezaste a ver ninguna película.")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .padding(18)
        .style(theme::surface_clean_style)
        .into()
    } else {
        let mut r = row![];
        for item in &continue_items {
            let matched = props
                .trending
                .iter()
                .find(|m| m.id == item.movie_id)
                .cloned()
                .or_else(|| props.services.catalog.get_by_id(&item.movie_id));
            let (primary, accent, poster) = matched
                .map(|m| {
                    let handle = props.images.handle_for(m.poster_url.as_deref());
                    (m.primary_rgb, m.accent_rgb, handle)
                })
                .unwrap_or((DEFAULT_PRIMARY, DEFAULT_ACCENT, None));
            r = r.push(progress_movie_card(item, primary, accent, poster));
        }
        horizontal_rail(r)
    };

    let mut trending_row = row![];
    for movie in props.trending {
        let poster = props.images.handle_for(movie.poster_url.as_deref());
        trending_row = trending_row.push(movie_card(movie, movie.primary_rgb, movie.accent_rgb, poster));
    }

    let status_pill: Element<'static, Message> = if props.loading_catalog {
        text("Sincronizando catálogo...").size(12).color(theme::TEXT_MUTED).into()
    } else if let Some(notice) = props.catalog_notice {
        text(notice.to_string()).size(12).color(theme::TEXT_MUTED).into()
    } else {
        Space::new().width(0).into()
    };

    let mut rails_col = column![
        text("Seguir viendo").size(18).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
        continue_section,
        Space::new().height(4),
        row![
            text("Tendencias ahora").size(18).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            status_pill,
        ]
        .align_y(Alignment::Center),
        horizontal_rail(trending_row),
    ]
    .spacing(16);

    if !props.top_rated.is_empty() {
        let mut top_rated_row = row![];
        for movie in props.top_rated {
            let poster = props.images.handle_for(movie.poster_url.as_deref());
            top_rated_row =
                top_rated_row.push(movie_card(movie, movie.primary_rgb, movie.accent_rgb, poster));
        }
        rails_col = rails_col
            .push(Space::new().height(4))
            .push(
                text("Mejor puntuadas")
                    .size(18)
                    .font(theme::FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
            )
            .push(horizontal_rail(top_rated_row));
    }

    let rails = container(rails_col).width(Length::Fill).padding([20, 36]);
    column![hero_section, rails].into()
}

pub(super) fn horizontal_rail(content: Row<'static, Message>) -> Element<'static, Message> {
    scrollable(container(content.spacing(16)).padding(Padding::new(0.0).bottom(12.0)))
        .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new()))
        .width(Length::Fill)
        .into()
}
