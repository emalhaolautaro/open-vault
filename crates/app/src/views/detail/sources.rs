use iced::widget::{button, column, container, row, text};
use iced::{Element, Length};
use openvault_core::models::{Movie, SubtitleTrack};

use crate::message::Message;
use crate::theme;

pub(super) fn quality_section(movie: &Movie, selected_idx: usize) -> Element<'static, Message> {
    let body: Element<'static, Message> = if !movie.sources.is_empty() {
        let mut cards = row![].spacing(12);
        for (idx, src) in movie.sources.iter().enumerate() {
            let selected = idx == selected_idx;
            let card = button(
                column![
                    text(format!("{} · {}", src.quality, src.torrent_type))
                        .size(14)
                        .font(theme::FONT_SEMIBOLD)
                        .color(if selected { theme::ACCENT } else { theme::TEXT_PRIMARY }),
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
        cards.wrap().into()
    } else {
        container(
            text("No se encontraron fuentes en el proveedor actual.")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .padding([18, 20])
        .style(theme::surface_clean_style)
        .into()
    };

    column![
        text("Calidad y fuentes torrent")
            .size(17)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        container(body).width(Length::Fill),
    ]
    .width(Length::Fill)
    .spacing(12)
    .into()
}

pub(super) fn subtitles_section(subs: &[SubtitleTrack]) -> Element<'static, Message> {
    let body: Element<'static, Message> = if subs.is_empty() {
        container(
            text("Sin subtítulos detectados en YIFY")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        )
        .width(Length::Fill)
        .padding([16, 20])
        .style(theme::surface_clean_style)
        .into()
    } else {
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
        pills.wrap().into()
    };

    column![
        text("Subtítulos").size(17).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
        body,
    ]
    .width(Length::Fill)
    .spacing(12)
    .into()
}
