use iced::widget::{Space, button, column, container, image, row, stack, text, text_input};
use iced::{Alignment, ContentFit, Element, Length, Padding};
use openvault_core::models::Movie;

use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::screen::Screen;
use crate::theme;

pub(super) fn hero_banner(
    movie: &Movie,
    is_favorite: bool,
    search_query: &str,
    backdrop: Option<image::Handle>,
) -> Element<'static, Message> {
    let top_bar = floating_top_bar(search_query);
    let meta = format!("{} · {} min · ★ {:.1}", movie.year, movie.runtime_mins, movie.rating);

    let play_btn = button(
        row![
            icon(Icon::Play, 15.0, theme::ON_ACCENT),
            text("Reproducir").size(14).font(theme::FONT_BOLD).color(theme::ON_ACCENT),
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
            if is_favorite { theme::ACCENT } else { theme::TEXT_PRIMARY },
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
        text("Ver ficha").size(13).font(theme::FONT_SEMIBOLD).color(theme::TEXT_PRIMARY),
    )
    .padding([11, 20])
    .style(theme::circle_icon_button_style(false))
    .on_press(Message::OpenDetail(movie.id.clone()));

    let hero_copy = column![
        text(meta).size(12).font(theme::FONT_SEMIBOLD).color(theme::ACCENT),
        text(movie.title.clone()).size(44).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
        container(text(movie.synopsis.clone()).size(14).color(theme::TEXT_SILVER)).max_width(500.0),
        Space::new().height(8),
        row![play_btn, fav_btn, detail_btn].spacing(12).align_y(Alignment::Center),
    ]
    .spacing(10);

    let bg_layer: Element<'static, Message> = match backdrop {
        Some(handle) => image(handle)
            .content_fit(ContentFit::Cover)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        None => container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::hero_backdrop_style(movie.primary_rgb, movie.accent_rgb))
            .into(),
    };

    let scrim_layer = container(Space::new().width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::hero_scrim_style);

    let fg_layer = container(
        column![top_bar, Space::new().height(Length::Fill), hero_copy]
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding { top: 22.0, right: 36.0, bottom: 32.0, left: 36.0 });

    container(stack![bg_layer, scrim_layer, fg_layer].width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(410.0))
        .clip(true)
        .into()
}

pub(super) fn floating_top_bar(search_query: &str) -> Element<'static, Message> {
    let search_input = text_input("Buscar películas, directores...", search_query)
        .on_input(Message::SearchChanged)
        .on_submit(Message::Navigate(Screen::Search))
        .padding([10, 18])
        .size(13)
        .width(Length::Fixed(300.0))
        .style(theme::floating_search_style);

    row![search_input]
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}
