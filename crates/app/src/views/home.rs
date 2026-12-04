use iced::widget::{Row, Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length, Padding};
use kino_core::models::Movie;
use kino_core::services::AppServices;

use crate::components::cards::{movie_card, progress_movie_card};
use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::screen::Screen;
use crate::theme;

const DEFAULT_PRIMARY: [u8; 3] = [34, 42, 62];
const DEFAULT_ACCENT: [u8; 3] = [245, 158, 11];

pub fn view(services: &AppServices, search_query: &str) -> Element<'static, Message> {
    let hero_section: Element<'static, Message> = match services.catalog.featured() {
        Some(movie) => {
            let is_fav = services.library.is_favorite(&movie.id);
            hero_banner(&movie, is_fav, search_query)
        }
        None => container(text("Sin película destacada").color(theme::TEXT_SECONDARY))
            .width(Length::Fill)
            .padding(36)
            .style(theme::surface_clean_style)
            .into(),
    };

    let continue_items = services.library.continue_watching();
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
            let (primary, accent) = services
                .catalog
                .get_by_id(&item.movie_id)
                .map(|m| (m.primary_rgb, m.accent_rgb))
                .unwrap_or((DEFAULT_PRIMARY, DEFAULT_ACCENT));
            r = r.push(progress_movie_card(item, primary, accent));
        }
        horizontal_rail(r)
    };

    let mut trending_row = row![];
    for movie in &services.catalog.trending() {
        trending_row = trending_row.push(movie_card(movie, movie.primary_rgb, movie.accent_rgb));
    }

    let rails = container(
        column![
            text("Seguir viendo")
                .size(18)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            continue_section,
            Space::new().height(4),
            text("Tendencias ahora")
                .size(18)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            horizontal_rail(trending_row),
        ]
        .spacing(16),
    )
    .width(Length::Fill)
    .padding([20, 36]);

    column![hero_section, rails].into()
}

fn hero_banner(movie: &Movie, is_favorite: bool, search_query: &str) -> Element<'static, Message> {
    let top_bar = floating_top_bar(search_query);
    let meta = format!(
        "{} · {} min · ★ {:.1}",
        movie.year, movie.runtime_mins, movie.rating
    );

    let play_btn = button(
        row![
            icon(Icon::Play, 15.0, theme::ON_ACCENT),
            text("Reproducir")
                .size(14)
                .font(theme::FONT_BOLD)
                .color(theme::ON_ACCENT),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 26])
    .style(theme::primary_pill_style)
    .on_press(Message::OpenPlayer(movie.id.clone()));

    let fav_btn = button(
        container(icon(
            Icon::Heart,
            16.0,
            if is_favorite {
                theme::ACCENT
            } else {
                theme::TEXT_PRIMARY
            },
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .width(Length::Fixed(42.0))
    .height(Length::Fixed(42.0))
    .padding(0)
    .style(theme::circle_icon_button_style(is_favorite))
    .on_press(Message::ToggleFavorite(movie.id.clone()));

    let detail_btn = button(
        text("Ver ficha")
            .size(13)
            .font(theme::FONT_SEMIBOLD)
            .color(theme::TEXT_PRIMARY),
    )
    .padding([11, 20])
    .style(theme::circle_icon_button_style(false))
    .on_press(Message::OpenDetail(movie.id.clone()));

    let hero_copy = column![
        text(meta)
            .size(12)
            .font(theme::FONT_SEMIBOLD)
            .color(theme::ACCENT),
        text(movie.title.clone())
            .size(44)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        container(
            text(movie.synopsis.clone())
                .size(14)
                .color(theme::TEXT_SILVER),
        )
        .max_width(500.0),
        Space::new().height(8),
        row![play_btn, fav_btn, detail_btn]
            .spacing(12)
            .align_y(Alignment::Center),
    ]
    .spacing(10);

    container(
        column![top_bar, Space::new().height(Length::Fill), hero_copy]
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(410.0))
    .padding(Padding { top: 22.0, right: 36.0, bottom: 32.0, left: 36.0 })
    .style(theme::hero_backdrop_style(movie.primary_rgb, movie.accent_rgb))
    .into()
}

fn floating_top_bar(search_query: &str) -> Element<'static, Message> {
    let search_input = text_input("Buscar películas, directores...", search_query)
        .on_input(Message::SearchChanged)
        .on_submit(Message::Navigate(Screen::Search))
        .padding([10, 18])
        .size(13)
        .width(Length::Fixed(300.0))
        .style(theme::floating_search_style);

    let quick_links = row![
        quick_link("Tendencias", Screen::Home),
        quick_link("Búsqueda", Screen::Search),
        quick_link("Estantería VHS", Screen::VhsShelf),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    row![search_input, Space::new().width(Length::Fill), quick_links]
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

fn quick_link(label: &'static str, target: Screen) -> Element<'static, Message> {
    button(
        text(label)
            .size(13)
            .font(theme::FONT_MEDIUM)
            .color(theme::TEXT_SILVER),
    )
    .padding([8, 12])
    .style(theme::ghost_icon_button_style)
    .on_press(Message::Navigate(target))
    .into()
}

fn horizontal_rail(content: Row<'static, Message>) -> Element<'static, Message> {
    scrollable(container(content.spacing(16)).padding(Padding::new(0.0).bottom(12.0)))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new(),
        ))
        .width(Length::Fill)
        .into()
}
