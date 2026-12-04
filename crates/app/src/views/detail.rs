use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length, Padding};
use kino_core::models::{Movie, SubtitleTrack};
use kino_core::services::AppServices;

use crate::components::cards::action_btn;
use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::theme;

pub fn view(
    services: &AppServices,
    movie_id: Option<&str>,
    selected_quality_idx: usize,
) -> Element<'static, Message> {
    let back_btn = button(
        row![
            icon(Icon::ArrowLeft, 15.0, theme::TEXT_PRIMARY),
            text("Volver")
                .size(13)
                .font(theme::FONT_MEDIUM)
                .color(theme::TEXT_PRIMARY),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([9, 16])
    .style(theme::circle_icon_button_style(false))
    .on_press(Message::GoBack);

    let Some(movie) = movie_id.and_then(|id| services.catalog.get_by_id(id)) else {
        return container(
            column![
                back_btn,
                container(text("Película no encontrada.").color(theme::TEXT_SECONDARY))
                    .width(Length::Fill)
                    .padding(24)
                    .style(theme::surface_clean_style),
            ]
            .spacing(20),
        )
        .padding([28, 36])
        .into();
    };

    let is_fav = services.library.is_favorite(&movie.id);
    let subs = services.subtitles.available_for(&movie.imdb_code);

    let backdrop = container(
        column![
            back_btn,
            row![poster_card(&movie), info_panel(&movie, is_fav)]
                .spacing(28)
                .align_y(Alignment::End)
                .wrap(),
        ]
        .spacing(24),
    )
    .width(Length::Fill)
    .padding(Padding { top: 24.0, right: 36.0, bottom: 32.0, left: 36.0 })
    .style(theme::hero_backdrop_style(movie.primary_rgb, movie.accent_rgb));

    let lower_body = container(
        column![
            quality_section(&movie, selected_quality_idx),
            subtitles_section(&subs),
        ]
        .spacing(24),
    )
    .width(Length::Fill)
    .padding([24, 36]);

    column![backdrop, lower_body].into()
}

fn poster_card(movie: &Movie) -> Element<'static, Message> {
    container(
        column![
            container(
                text(format!("★ {:.1}", movie.rating))
                    .size(11)
                    .font(theme::FONT_SEMIBOLD)
                    .color(theme::ACCENT),
            )
            .padding([4, 8])
            .style(theme::badge_amber_style),
            Space::new().height(Length::Fill),
            text(movie.title.clone())
                .size(18)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(format!("{}", movie.year))
                .size(12)
                .color(theme::TEXT_SILVER),
        ]
        .spacing(6),
    )
    .width(Length::Fixed(210.0))
    .height(Length::Fixed(310.0))
    .padding(18)
    .style(theme::poster_style(movie.primary_rgb, movie.accent_rgb))
    .into()
}

fn info_panel(movie: &Movie, is_favorite: bool) -> Element<'static, Message> {
    let meta = format!(
        "{} · {} min · ★ {:.1} · Dir. {}",
        movie.year, movie.runtime_mins, movie.rating, movie.director
    );

    let play_btn = button(
        row![
            icon(Icon::Play, 15.0, theme::ON_ACCENT),
            text("Reproducir ahora")
                .size(14)
                .font(theme::FONT_BOLD)
                .color(theme::ON_ACCENT),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([12, 24])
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

    let actions = row![
        play_btn,
        action_btn(
            Icon::Download,
            "Descargar offline",
            false,
            Message::StartDownload(movie.id.clone()),
        ),
        fav_btn,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .wrap();

    container(
        column![
            text(movie.title.clone())
                .size(40)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(meta)
                .size(13)
                .font(theme::FONT_SEMIBOLD)
                .color(theme::ACCENT),
            text(movie.genres.join(" · "))
                .size(12)
                .color(theme::TEXT_SILVER),
            container(
                text(movie.synopsis.clone())
                    .size(14)
                    .color(theme::TEXT_SILVER),
            )
            .max_width(580.0),
            Space::new().height(10),
            actions,
        ]
        .spacing(10),
    )
    .width(Length::FillPortion(2))
    .into()
}

fn quality_section(movie: &Movie, selected_idx: usize) -> Element<'static, Message> {
    let mut cards = row![].spacing(12);
    for (idx, src) in movie.sources.iter().enumerate() {
        let selected = idx == selected_idx;
        let card = button(
            column![
                text(format!("{} · {}", src.quality, src.torrent_type))
                    .size(14)
                    .font(theme::FONT_SEMIBOLD)
                    .color(if selected {
                        theme::ACCENT
                    } else {
                        theme::TEXT_PRIMARY
                    }),
                text(format!("{} · {} seeds / {} peers", src.size, src.seeds, src.peers))
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(4),
        )
        .padding([12, 18])
        .style(theme::quality_button_style(selected))
        .on_press(Message::SelectQuality(idx));
        cards = cards.push(card);
    }

    column![
        text("Fuentes y calidad disponibles")
            .size(17)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        cards.wrap(),
    ]
    .spacing(12)
    .into()
}

fn subtitles_section(subs: &[SubtitleTrack]) -> Element<'static, Message> {
    let mut pills = row![].spacing(10);
    for track in subs {
        pills = pills.push(
            container(
                text(format!("{} ({})", track.language, track.source))
                    .size(12)
                    .color(theme::TEXT_SILVER),
            )
            .padding([8, 14])
            .style(theme::surface_clean_style),
        );
    }

    column![
        text("Subtítulos detectados")
            .size(17)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        pills.wrap(),
    ]
    .spacing(12)
    .into()
}
