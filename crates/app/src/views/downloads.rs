use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length};
use openvault_core::models::{DownloadItem, DownloadState};

use crate::components::cards::{action_btn, progress_bar};
use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::theme;

pub fn view(
    items: &[DownloadItem],
    disk_usage_gb: (f32, f32),
    notice: Option<&str>,
) -> Element<'static, Message> {
    let (used_gb, total_gb) = disk_usage_gb;
    let disk_ratio = if total_gb > 0.0 { used_gb / total_gb } else { 0.0 };

    let disk_card = container(
        column![
            row![
                text("Almacenamiento offline")
                    .size(14)
                    .font(theme::FONT_SEMIBOLD)
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                text(format!("{used_gb:.1} GB / {total_gb:.0} GB")).size(13).color(theme::ACCENT),
            ]
            .align_y(Alignment::Center),
            progress_bar(disk_ratio, 6.0, theme::ACCENT),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(18)
    .style(theme::card_style);

    let active: Vec<&DownloadItem> = items
        .iter()
        .filter(|i| !matches!(i.state, DownloadState::Completed))
        .collect();
    let completed: Vec<&DownloadItem> = items
        .iter()
        .filter(|i| matches!(i.state, DownloadState::Completed))
        .collect();

    let active_section: Element<'static, Message> = if active.is_empty() {
        empty_box("Sin transferencias activas o pausadas.")
    } else {
        let mut col = column![].spacing(12);
        for item in active {
            col = col.push(active_download_row(item));
        }
        col.into()
    };

    let completed_section: Element<'static, Message> = if completed.is_empty() {
        empty_box("Todavía no tenés películas descargadas para ver offline.")
    } else {
        let mut grid = row![].spacing(16);
        for item in completed {
            grid = grid.push(completed_card(item));
        }
        grid.wrap().into()
    };

    let mut page = column![
        text("Descargas")
            .size(28)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        text("Transferencias activas y biblioteca disponible sin conexión.")
            .size(13)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(18);
    if let Some(msg) = notice {
        page = page.push(
            container(text(msg.to_string()).size(13).color(theme::ACCENT))
                .width(Length::Fill)
                .padding([12, 16])
                .style(theme::card_style),
        );
    }
    page.push(disk_card)
        .push(
            text("En progreso y pausadas")
                .size(17)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
        )
        .push(active_section)
        .push(
            text("Listas para ver offline")
                .size(17)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
        )
        .push(completed_section)
        .into()
}

fn empty_box(msg: &'static str) -> Element<'static, Message> {
    container(text(msg).size(13).color(theme::TEXT_SECONDARY))
        .width(Length::Fill)
        .padding(18)
        .style(theme::card_style)
        .into()
}

fn active_download_row(item: &DownloadItem) -> Element<'static, Message> {
    let pct = item.progress_ratio() * 100.0;
    let (status_line, toggle_icon, toggle_label) = match &item.state {
        DownloadState::Downloading { speed_mbps, peers, eta } => (
            format!(
                "{pct:.0}% · {:.2} / {:.2} GB · {:.2} MB/s · {} peers · ETA {}",
                item.downloaded_gb, item.total_gb, speed_mbps, peers, eta
            ),
            Icon::Pause,
            "Pausar",
        ),
        DownloadState::Paused => (
            format!("{pct:.0}% · {:.2} / {:.2} GB · En pausa", item.downloaded_gb, item.total_gb),
            Icon::Play,
            "Reanudar",
        ),
        DownloadState::Completed => ("100% · Completada".to_string(), Icon::Play, "Ver"),
    };

    container(
        column![
            row![
                column![
                    text(format!("{} · {}", item.title, item.quality))
                        .size(15)
                        .font(theme::FONT_SEMIBOLD)
                        .color(theme::TEXT_PRIMARY),
                    text(status_line).size(12).color(theme::TEXT_SECONDARY),
                ]
                .spacing(4),
                Space::new().width(Length::Fill),
                action_btn(toggle_icon, toggle_label, false, Message::ToggleDownloadPause(item.movie_id.clone())),
                button(icon(Icon::X, 14.0, theme::TEXT_SECONDARY))
                    .padding(8)
                    .style(theme::secondary_button_style)
                    .on_press(Message::CancelDownload(item.movie_id.clone())),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            progress_bar(item.progress_ratio(), 5.0, theme::ACCENT),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(16)
    .style(theme::card_style)
    .into()
}

fn completed_card(item: &DownloadItem) -> Element<'static, Message> {
    let header_btn = button(
        column![
            container(text("OFFLINE").size(10).color(theme::ACCENT))
                .padding([3, 8])
                .style(theme::badge_amber_style),
            text(item.title.clone()).size(16).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
            text(format!("{} · {:.1} GB", item.quality, item.total_gb))
                .size(12)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(6),
    )
    .width(Length::Fill)
    .padding(0)
    .style(theme::ghost_icon_button_style)
    .on_press(Message::OpenDetail(item.movie_id.clone()));

    container(
        column![
            header_btn,
            Space::new().height(Length::Fill),
            row![
                action_btn(Icon::Play, "Ver", true, Message::OpenPlayer(item.movie_id.clone())),
                Space::new().width(Length::Fill),
                button(icon(Icon::Trash2, 14.0, theme::TEXT_SECONDARY))
                    .padding(7)
                    .style(theme::secondary_button_style)
                    .on_press(Message::CancelDownload(item.movie_id.clone())),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(240.0))
    .height(Length::Fixed(164.0))
    .padding(16)
    .style(theme::card_style)
    .into()
}
