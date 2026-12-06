mod banner;
mod sources;

use iced::widget::{Space, button, column, container, image, row, stack, text};
use iced::{Alignment, ContentFit, Element, Length, Padding};
use openvault_core::models::{Movie, SubtitleTrack};
use openvault_core::services::AppServices;

use crate::components::icons::{Icon, icon};
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::theme;

const HERO_HEIGHT: f32 = 500.0;
const SKELETON_PRIMARY: [u8; 3] = [34, 42, 62];
const SKELETON_ACCENT: [u8; 3] = [138, 43, 226];

pub fn view(
    services: &AppServices,
    movie: Option<&Movie>,
    images: &ImageStore,
    subtitles: &[SubtitleTrack],
    selected_quality_idx: usize,
    loading_detail: bool,
    is_downloaded: bool,
) -> Element<'static, Message> {
    let back_btn = back_button();

    if loading_detail {
        return loading_detail_view(back_btn);
    }

    let Some(movie) = movie else {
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
    let poster = images.handle_for(movie.poster_url.as_deref());
    let backdrop_handle = images
        .handle_for(movie.backdrop_url.as_deref())
        .or_else(|| poster.clone());

    let bg_layer: Element<'static, Message> = match backdrop_handle {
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
        column![
            back_btn,
            Space::new().height(Length::Fill),
            row![
                banner::poster_card(movie, poster),
                banner::info_panel(movie, is_fav, is_downloaded),
            ]
                .spacing(28)
                .align_y(Alignment::End)
                .width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding { top: 22.0, right: 36.0, bottom: 28.0, left: 36.0 });

    let backdrop = container(
        stack![bg_layer, scrim_layer, fg_layer].width(Length::Fill).height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(HERO_HEIGHT))
    .clip(true);

    let lower_body = container(
        column![
            sources::quality_section(movie, selected_quality_idx),
            sources::subtitles_section(subtitles),
        ]
        .spacing(20),
    )
    .width(Length::Fill)
    .padding([20, 36]);

    column![backdrop, lower_body].spacing(0).into()
}

fn back_button() -> Element<'static, Message> {
    button(
        row![
            icon(Icon::ArrowLeft, 15.0, theme::TEXT_PRIMARY),
            text("Volver").size(13).font(theme::FONT_MEDIUM).color(theme::TEXT_PRIMARY),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([9, 16])
    .style(theme::circle_icon_button_style(false))
    .on_press(Message::GoBack)
    .into()
}

fn skeleton_box(width: f32, height: f32) -> Element<'static, Message> {
    container(Space::new().width(Length::Fixed(width)).height(Length::Fixed(height)))
        .style(theme::surface_clean_style)
        .into()
}

fn loading_detail_view(back_btn: Element<'static, Message>) -> Element<'static, Message> {
    let skeleton_info = column![
        text("Cargando ficha y fuentes torrent...")
            .size(13)
            .font(theme::FONT_SEMIBOLD)
            .color(theme::ACCENT),
        skeleton_box(360.0, 38.0),
        skeleton_box(280.0, 16.0),
        skeleton_box(520.0, 54.0),
        Space::new().height(6),
        row![skeleton_box(140.0, 42.0), skeleton_box(160.0, 42.0)].spacing(12),
    ]
    .spacing(12);

    let hero = container(
        column![
            back_btn,
            Space::new().height(Length::Fill),
            row![skeleton_box(200.0, 300.0), skeleton_info]
                .spacing(28)
                .align_y(Alignment::End)
                .width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(HERO_HEIGHT))
    .padding(Padding { top: 22.0, right: 36.0, bottom: 28.0, left: 36.0 })
    .style(theme::hero_backdrop_style(SKELETON_PRIMARY, SKELETON_ACCENT));

    let lower = container(
        column![
            text("Calidad y fuentes torrent")
                .size(17)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            row![skeleton_box(190.0, 58.0), skeleton_box(190.0, 58.0), skeleton_box(190.0, 58.0)]
                .spacing(12),
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .padding([20, 36]);

    column![hero, lower].spacing(0).into()
}
