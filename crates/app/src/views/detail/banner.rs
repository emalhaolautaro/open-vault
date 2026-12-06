use iced::widget::{Space, button, column, container, image, row, text};
use iced::{Alignment, ContentFit, Element, Length};
use openvault_core::models::Movie;

use crate::components::cards::action_btn;
use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::theme;

pub(super) fn poster_card(movie: &Movie, poster: Option<image::Handle>) -> Element<'static, Message> {
    let content: Element<'static, Message> = match poster {
        Some(handle) => image(handle)
            .content_fit(ContentFit::Cover)
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        None => container(
            column![
                Space::new().height(Length::Fill),
                text(movie.title.clone())
                    .size(18)
                    .font(theme::FONT_BOLD)
                    .color(theme::TEXT_PRIMARY)
                    .width(Length::Fill)
                    .wrapping(text::Wrapping::Word),
                text(format!("{}", movie.year)).size(12).color(theme::TEXT_SILVER),
            ]
            .spacing(6),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(18)
        .into(),
    };

    container(content)
        .width(Length::Fixed(200.0))
        .height(Length::Fixed(300.0))
        .clip(true)
        .style(theme::poster_style(movie.primary_rgb, movie.accent_rgb))
        .into()
}

pub(super) fn info_panel(
    movie: &Movie,
    is_favorite: bool,
    is_downloaded: bool,
) -> Element<'static, Message> {
    let mut meta_items = row![
        text(format!("{}", movie.year)).size(13).font(theme::FONT_SEMIBOLD).color(theme::ACCENT),
        text("·").size(13).color(theme::TEXT_MUTED),
        text(format!("{} min", movie.runtime_mins))
            .size(13)
            .font(theme::FONT_SEMIBOLD)
            .color(theme::ACCENT),
        text("·").size(13).color(theme::TEXT_MUTED),
        text(format!("★ {:.1}", movie.rating))
            .size(13)
            .font(theme::FONT_SEMIBOLD)
            .color(theme::ACCENT),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if !movie.director.trim().is_empty() {
        meta_items = meta_items
            .push(text("·").size(13).color(theme::TEXT_MUTED))
            .push(
                text(format!("Dir. {}", movie.director))
                    .size(13)
                    .font(theme::FONT_SEMIBOLD)
                    .color(theme::ACCENT),
            );
    }

    if is_downloaded {
        meta_items = meta_items.push(
            container(text("OFFLINE").size(10).font(theme::FONT_BOLD).color(theme::ACCENT))
                .padding([3, 8])
                .style(theme::badge_amber_style),
        );
    }

    let mut genre_row = row![].spacing(8).align_y(Alignment::Center);
    for (idx, genre) in movie.genres.iter().enumerate() {
        if idx > 0 {
            genre_row = genre_row.push(text("·").size(12).color(theme::TEXT_MUTED));
        }
        genre_row = genre_row.push(text(genre.clone()).size(12).color(theme::TEXT_SILVER));
    }

    let play_label = if is_downloaded { "Reproducir offline" } else { "Reproducir" };
    let play_btn = button(
        row![
            icon(Icon::Play, 15.0, theme::ON_ACCENT),
            text(play_label).size(14).font(theme::FONT_BOLD).color(theme::ON_ACCENT),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 24])
    .style(theme::primary_pill_style)
    .on_press(Message::OpenPlayer(movie.id.clone()));

    let download_btn = if is_downloaded {
        action_btn(Icon::Trash2, "Borrar descarga", false, Message::CancelDownload(movie.id.clone()))
    } else {
        action_btn(Icon::Download, "Descargar offline", false, Message::StartDownload(movie.id.clone()))
    };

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

    let actions = row![play_btn, download_btn, fav_btn]
        .spacing(12)
        .align_y(Alignment::Center)
        .wrap();

    container(
        column![
            text(movie.title.clone())
                .size(36)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY)
                .width(Length::Fill)
                .wrapping(text::Wrapping::Word),
            meta_items.wrap(),
            genre_row.wrap(),
            container(
                text(movie.synopsis.clone())
                    .size(14)
                    .color(theme::TEXT_SILVER)
                    .width(Length::Fill)
                    .wrapping(text::Wrapping::Word),
            )
            .max_width(680.0),
            Space::new().height(8),
            actions,
        ]
        .width(Length::Fill)
        .spacing(9),
    )
    .width(Length::Fill)
    .into()
}
