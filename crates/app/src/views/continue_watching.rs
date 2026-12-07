use iced::widget::{Space, button, column, container, image, row, text};
use iced::{Alignment, Element, Length};
use openvault_core::models::WatchProgress;
use openvault_core::services::AppServices;

use crate::components::cards::{action_btn, progress_bar, progress_movie_card};
use crate::components::icons::{Icon, icon};
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::movie_store::MovieStore;
use crate::theme;

const DEFAULT_PRIMARY: [u8; 3] = [34, 42, 62];
const DEFAULT_ACCENT: [u8; 3] = [245, 158, 11];

pub fn view(
    services: &AppServices,
    store: &MovieStore,
    images: &ImageStore,
) -> Element<'static, Message> {
    let items = services.library.continue_watching();

    let clear_btn: Element<'static, Message> = if items.is_empty() {
        Space::new().width(0).into()
    } else {
        action_btn(Icon::Trash2, "Limpiar historial", false, Message::ClearHistory)
    };

    let header = row![
        column![
            text("Seguir viendo")
                .size(28)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text("Retomá exactamente donde dejaste en tus películas recientes.")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(4),
        Space::new().width(Length::Fill),
        clear_btn,
    ]
    .align_y(Alignment::Center);

    let Some((featured, rest)) = items.split_first() else {
        return column![
            header,
            container(
                text("No tenés películas en progreso en este momento.")
                    .size(14)
                    .color(theme::TEXT_SECONDARY),
            )
            .width(Length::Fill)
            .padding(28)
            .style(theme::surface_clean_style),
        ]
        .spacing(20)
        .into();
    };

    let mut grid = row![].spacing(16);
    for item in rest {
        let (primary, accent, poster) = movie_visuals(services, store, images, &item.movie_id);
        let remove_btn = button(icon(Icon::X, 13.0, theme::TEXT_SECONDARY))
            .padding(6)
            .style(theme::ghost_icon_button_style)
            .on_press(Message::RemoveProgress(item.movie_id.clone()));

        grid = grid.push(
            column![
                progress_movie_card(item, primary, accent, poster),
                row![
                    Space::new().width(Length::Fill),
                    remove_btn,
                ]
                .width(Length::Fixed(250.0)),
            ]
            .spacing(4),
        );
    }

    let mut col = column![header, featured_resume_card(featured)].spacing(22);
    if !rest.is_empty() {
        col = col
            .push(
                text("Más en progreso")
                    .size(17)
                    .font(theme::FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
            )
            .push(grid.wrap());
    }
    col.into()
}

fn movie_visuals(
    services: &AppServices,
    store: &MovieStore,
    images: &ImageStore,
    movie_id: &str,
) -> ([u8; 3], [u8; 3], Option<image::Handle>) {
    let movie = store
        .get(movie_id)
        .or_else(|| services.library.favorites().iter().find(|m| m.id == movie_id));
    movie
        .map(|m| {
            let poster = images.handle_for(m.poster_url.as_deref());
            (m.primary_rgb, m.accent_rgb, poster)
        })
        .unwrap_or((DEFAULT_PRIMARY, DEFAULT_ACCENT, None))
}

fn featured_resume_card(item: &WatchProgress) -> Element<'static, Message> {
    let meta = format!(
        "{} · {} · Sub: {}",
        item.remaining_label(),
        item.quality,
        item.subtitle_lang
    );

    container(
        column![
            container(
                text("REANUDAR RECIENTE")
                    .size(11)
                    .font(theme::FONT_SEMIBOLD)
                    .color(theme::ACCENT),
            )
            .padding([4, 10])
            .style(theme::badge_amber_style),
            text(item.title.clone())
                .size(26)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(meta).size(13).color(theme::TEXT_SECONDARY),
            progress_bar(item.progress_ratio(), 4.0, theme::ACCENT),
            row![
                action_btn(
                    Icon::Play,
                    "Reanudar",
                    true,
                    Message::OpenPlayer(item.movie_id.clone()),
                ),
                action_btn(
                    Icon::X,
                    "Quitar",
                    false,
                    Message::RemoveProgress(item.movie_id.clone()),
                ),
            ]
            .spacing(12)
            .wrap(),
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .padding(24)
    .style(theme::surface_clean_style)
    .into()
}
