use iced::widget::{button, column, container, pick_list, row, text, text_input};
use iced::{Alignment, Element, Length};
use openvault_core::models::{SearchFilter, SortOrder};
use openvault_core::providers::TMDB_GENRES;

use crate::components::cards::movie_card;
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::movie_store::MovieStore;
use crate::theme;

const QUALITY_OPTIONS: [&str; 4] = ["Todas", "2160p", "1080p", "720p"];

pub struct SearchViewProps<'a> {
    pub store: &'a MovieStore,
    pub images: &'a ImageStore,
    pub filter: &'a SearchFilter,
    pub loading: bool,
    pub loading_more: bool,
    pub can_load_more: bool,
}

pub fn view(props: SearchViewProps<'_>) -> Element<'static, Message> {
    let search_bar = text_input("Buscar por título, director o año...", &props.filter.query)
        .on_input(Message::SearchChanged)
        .padding([12, 16])
        .style(theme::input_style);

    let mut genre_options = vec!["Todos".to_string()];
    genre_options.extend(TMDB_GENRES.iter().map(|g| (*g).to_string()));
    let selected_genre = props.filter.genre.clone().unwrap_or_else(|| "Todos".to_string());

    let quality_options: Vec<String> = QUALITY_OPTIONS.iter().map(|s| (*s).to_string()).collect();
    let selected_quality = props.filter.quality.clone().unwrap_or_else(|| "Todas".to_string());

    let genre_picker = labeled_picker(
        "Género",
        pick_list(genre_options, Some(selected_genre), Message::GenreChanged)
            .padding([8, 12])
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style),
    );

    let sort_picker = labeled_picker(
        "Orden",
        pick_list(SortOrder::ALL, Some(props.filter.sort), Message::SortChanged)
            .padding([8, 12])
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style),
    );

    let quality_picker = labeled_picker(
        "Calidad",
        pick_list(quality_options, Some(selected_quality), Message::QualityFilterChanged)
            .padding([8, 12])
            .style(theme::pick_list_style)
            .menu_style(theme::menu_style),
    );

    let filters = row![genre_picker, sort_picker, quality_picker].spacing(14).wrap();

    let result_count = props.store.search_len();
    let results_label = if props.loading {
        "Buscando películas...".to_string()
    } else {
        format!("{result_count} resultados encontrados")
    };

    let grid_section: Element<'static, Message> = if props.loading && result_count == 0 {
        container(
            text("Buscando películas...")
                .size(14)
                .color(theme::TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .padding(24)
        .style(theme::surface_clean_style)
        .into()
    } else if result_count == 0 {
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
        for movie in props.store.search_results() {
            let poster = props.images.handle_for(movie.poster_url.as_deref());
            grid = grid.push(movie_card(movie, movie.primary_rgb, movie.accent_rgb, poster));
        }
        grid.wrap().into()
    };

    let mut content = column![
        text("Búsqueda").size(28).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
        search_bar,
        filters,
        text(results_label).size(13).color(theme::TEXT_SECONDARY),
        grid_section,
    ]
    .spacing(18);

    if result_count > 0 && props.can_load_more && !props.loading {
        let btn_label = if props.loading_more {
            "Cargando más..."
        } else {
            "Cargar más películas"
        };
        let mut load_more_btn = button(
            text(btn_label)
                .size(13)
                .font(theme::FONT_SEMIBOLD)
                .color(theme::TEXT_PRIMARY),
        )
        .padding([10, 22])
        .style(theme::secondary_button_style);

        if !props.loading_more {
            load_more_btn = load_more_btn.on_press(Message::LoadMoreSearch);
        }

        content = content.push(
            container(load_more_btn)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .padding([8, 0]),
        );
    }

    content.into()
}

fn labeled_picker<'a>(
    label: &'static str,
    picker: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label).size(12).font(theme::FONT_MEDIUM).color(theme::TEXT_SECONDARY),
        picker.into(),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
