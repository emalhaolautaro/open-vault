use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Element, Length, Padding};

use crate::message::Message;
use crate::theme;

use super::{DEFAULT_ACCENT, DEFAULT_PRIMARY, hero, horizontal_rail};

pub(super) fn loading_home_skeleton(search_query: &str) -> Element<'static, Message> {
    let skeleton_hero = container(
        column![
            hero::floating_top_bar(search_query),
            Space::new().height(Length::Fill),
            text("Cargando catálogo...")
                .size(13)
                .font(theme::FONT_SEMIBOLD)
                .color(theme::ACCENT),
            container(Space::new().width(Length::Fixed(340.0)).height(Length::Fixed(38.0)))
                .style(theme::surface_clean_style),
            container(Space::new().width(Length::Fixed(460.0)).height(Length::Fixed(18.0)))
                .style(theme::surface_clean_style),
            Space::new().height(8),
            row![
                container(Space::new().width(Length::Fixed(130.0)).height(Length::Fixed(40.0)))
                    .style(theme::surface_clean_style),
                container(Space::new().width(Length::Fixed(110.0)).height(Length::Fixed(40.0)))
                    .style(theme::surface_clean_style),
            ]
            .spacing(12),
        ]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fixed(410.0))
    .padding(Padding { top: 22.0, right: 36.0, bottom: 32.0, left: 36.0 })
    .style(theme::hero_backdrop_style(DEFAULT_PRIMARY, DEFAULT_ACCENT));

    let mut skeleton_row = row![];
    for _ in 0..5 {
        skeleton_row = skeleton_row.push(
            container(Space::new().width(Length::Fixed(250.0)).height(Length::Fixed(146.0)))
                .style(theme::surface_clean_style),
        );
    }

    let rails = container(
        column![
            row![
                text("Tendencias ahora")
                    .size(18)
                    .font(theme::FONT_BOLD)
                    .color(theme::TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                text("Cargando catálogo...").size(12).color(theme::TEXT_MUTED),
            ]
            .align_y(Alignment::Center),
            horizontal_rail(skeleton_row),
        ]
        .spacing(16),
    )
    .width(Length::Fill)
    .padding([20, 36]);

    column![skeleton_hero, rails].into()
}
