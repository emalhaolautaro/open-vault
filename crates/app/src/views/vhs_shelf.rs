use iced::widget::{Space, button, column, container, image, row, scrollable, text};
use iced::{Alignment, ContentFit, Element, Length, Padding};
use openvault_core::models::Movie;
use openvault_core::services::AppServices;

use crate::components::cards::action_btn;
use crate::components::icons::Icon;
use crate::image_store::ImageStore;
use crate::message::Message;
use crate::theme;

pub fn view(
    services: &AppServices,
    images: &ImageStore,
    selected_vhs: usize,
) -> Element<'static, Message> {
    let favorites = services.library.favorites();

    if favorites.is_empty() {
        return column![
            text("Estantería VHS").size(28).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
            container(
                column![
                    text("Tu estantería está vacía.")
                        .size(16)
                        .font(theme::FONT_SEMIBOLD)
                        .color(theme::TEXT_PRIMARY),
                    text("Guardá películas desde Inicio o desde la ficha de detalle para coleccionarlas acá.")
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(28)
            .style(theme::surface_clean_style),
        ]
        .spacing(20)
        .into();
    }

    let safe_idx = selected_vhs.min(favorites.len().saturating_sub(1));
    let mut shelf_row = row![].spacing(10).align_y(Alignment::End);
    for (idx, movie) in favorites.iter().enumerate() {
        let poster = images.handle_for(movie.poster_url.as_deref());
        shelf_row = shelf_row.push(tape_card(idx, movie, idx == safe_idx, poster));
    }

    let shelf_stage = column![
        scrollable(container(shelf_row).padding(Padding {
            top: 14.0,
            right: 12.0,
            bottom: 0.0,
            left: 12.0,
        }))
        .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new()))
        .width(Length::Fill),
        container(Space::new().height(12))
            .width(Length::Fill)
            .style(theme::shelf_plank_style),
    ];

    column![
        text("Estantería VHS").size(28).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
        text("Hacé clic en una cinta para sacarla de la estantería y reproducirla o ver su ficha.")
            .size(13)
            .color(theme::TEXT_SECONDARY),
        shelf_stage,
        selected_footer(&favorites[safe_idx]),
    ]
    .spacing(20)
    .into()
}

fn tape_card(
    idx: usize,
    movie: &Movie,
    selected: bool,
    poster: Option<image::Handle>,
) -> Element<'static, Message> {
    let (width, height) = if selected { (220.0, 330.0) } else { (78.0, 290.0) };
    let accent = theme::rgb_to_color(movie.accent_rgb);

    let inner: Element<'static, Message> = if selected {
        match poster {
            Some(handle) => image(handle)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            None => container(
                text(movie.title.clone())
                    .size(16)
                    .font(theme::FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(16)
            .into(),
        }
    } else {
        container(
            column![
                container(Space::new().width(28).height(4)).style(theme::progress_fill_style(accent)),
                Space::new().height(Length::Fill),
                text(movie.title.clone())
                    .size(11)
                    .font(theme::FONT_SEMIBOLD)
                    .color(theme::TEXT_PRIMARY),
                Space::new().height(Length::Fill),
            ]
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .into()
    };

    button(
        container(inner)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .clip(true)
            .style(theme::vhs_spine_style(movie.primary_rgb, movie.accent_rgb, selected)),
    )
    .padding(0)
    .style(theme::nav_button_style(false))
    .on_press(Message::SelectVhs(idx))
    .into()
}

fn selected_footer(movie: &Movie) -> Element<'static, Message> {
    let meta = if movie.director.trim().is_empty() {
        format!("{} · {} min · ★ {:.1}", movie.year, movie.runtime_mins, movie.rating)
    } else {
        format!(
            "{} · {} min · ★ {:.1} · Dir. {}",
            movie.year, movie.runtime_mins, movie.rating, movie.director
        )
    };

    container(
        row![
            column![
                text(movie.title.clone()).size(18).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
                text(meta).size(13).color(theme::TEXT_SECONDARY),
            ]
            .spacing(4),
            Space::new().width(Length::Fill),
            row![
                button(text("Ver ficha completa").size(13).font(theme::FONT_MEDIUM).color(theme::TEXT_PRIMARY))
                    .padding([10, 16])
                    .style(theme::secondary_button_style)
                    .on_press(Message::OpenDetail(movie.id.clone())),
                action_btn(Icon::Trash2, "Quitar", false, Message::ToggleFavorite(movie.id.clone())),
                action_btn(Icon::Play, "Reproducir cinta", true, Message::OpenPlayer(movie.id.clone())),
            ]
            .spacing(10)
            .wrap(),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .wrap(),
    )
    .width(Length::Fill)
    .padding(20)
    .style(theme::surface_clean_style)
    .into()
}
