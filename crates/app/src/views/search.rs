use iced::widget::{column, container, pick_list, row, text, text_input};
use iced::{Alignment, Element, Length};
use kino_core::models::{SearchFilter, SortOrder};
use kino_core::services::AppServices;

use crate::components::cards::movie_card;
use crate::message::Message;
use crate::theme;

const QUALITY_OPTIONS: [&str; 4] = ["Todas", "2160p", "1080p", "720p"];

pub fn view(services: &AppServices, filter: &SearchFilter) -> Element<'static, Message> {
    let search_bar = text_input("Buscar por título, director o año...", &filter.query)
        .on_input(Message::SearchChanged)
        .padding([12, 16])
        .style(theme::input_style);

    let mut genre_options = vec!["Todos".to_string()];
    genre_options.extend(services.catalog.genres());
    let selected_genre = filter
        .genre
        .clone()
        .unwrap_or_else(|| "Todos".to_string());

    let quality_options: Vec<String> = QUALITY_OPTIONS.iter().map(|s| (*s).to_string()).collect();
    let selected_quality = filter
        .quality
        .clone()
        .unwrap_or_else(|| "Todas".to_string());

    let genre_picker = labeled_picker(
        "Género",
        pick_list(genre_options, Some(selected_genre), Message::GenreChanged)
            .padding([8, 12])
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style),
    );

    let sort_picker = labeled_picker(
        "Orden",
        pick_list(SortOrder::ALL, Some(filter.sort), Message::SortChanged)
            .padding([8, 12])
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style),
    );

    let quality_picker = labeled_picker(
        "Calidad",
        pick_list(
            quality_options,
            Some(selected_quality),
            Message::QualityFilterChanged,
        )
        .padding([8, 12])
        .style(theme::pick_list_style)
        .menu_style(theme::menu_style),
    );

    let filters = row![genre_picker, sort_picker, quality_picker]
        .spacing(14)
        .wrap();

    let results = services.catalog.search(filter);
    let results_label = format!("{} resultados encontrados", results.len());

    let grid_section: Element<'static, Message> = if results.is_empty() {
        container(
            text("No se encontraron películas con los filtros actuales.")
                .size(14)
                .color(theme::TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .padding(24)
        .style(theme::surface_clean_style)
        .into()
    } else {
        let mut grid = row![].spacing(16);
        for movie in &results {
            grid = grid.push(movie_card(movie, movie.primary_rgb, movie.accent_rgb));
        }
        grid.wrap().into()
    };

    column![
        text("Búsqueda")
            .size(28)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        search_bar,
        filters,
        text(results_label).size(13).color(theme::TEXT_SECONDARY),
        grid_section,
    ]
    .spacing(18)
    .into()
}

fn labeled_picker<'a>(
    label: &'static str,
    picker: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(12)
            .font(theme::FONT_MEDIUM)
            .color(theme::TEXT_SECONDARY),
        picker.into(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
