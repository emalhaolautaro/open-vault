use iced::widget::{Space, button, column, container, image, row, stack, text};
use iced::{Alignment, Color, ContentFit, Element, Length, Theme};
use openvault_core::models::{Movie, WatchProgress};

use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::theme;

pub fn progress_bar(ratio: f32, height: f32, fill_color: Color) -> Element<'static, Message> {
    let clamped = ratio.clamp(0.0, 1.0);
    let filled = (clamped * 1000.0).round() as u16;
    let remaining = 1000u16.saturating_sub(filled);

    let mut bar = row![].width(Length::Fill).height(Length::Fixed(height));
    if filled > 0 {
        bar = bar.push(
            container(Space::new().height(height))
                .width(Length::FillPortion(filled))
                .style(theme::progress_fill_style(fill_color)),
        );
    }
    if remaining > 0 {
        bar = bar.push(
            Space::new()
                .width(Length::FillPortion(remaining))
                .height(height),
        );
    }

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .style(theme::progress_track_style)
        .into()
}

pub fn action_btn(
    kind: Icon,
    label: &'static str,
    primary: bool,
    on_press: Message,
) -> Element<'static, Message> {
    let fg = if primary {
        theme::ON_ACCENT
    } else {
        theme::TEXT_PRIMARY
    };
    let style: fn(&Theme, button::Status) -> button::Style = if primary {
        theme::primary_pill_style
    } else {
        theme::secondary_button_style
    };
    button(
        row![
            icon(kind, 14.0, fg),
            text(label)
                .size(13)
                .font(if primary {
                    theme::FONT_SEMIBOLD
                } else {
                    theme::FONT_MEDIUM
                })
                .color(fg),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([10, 18])
    .style(style)
    .on_press(on_press)
    .into()
}

pub fn movie_card(
    movie: &Movie,
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    poster: Option<image::Handle>,
) -> Element<'static, Message> {
    let quality = movie
        .sources
        .first()
        .map(|s| s.quality.as_str())
        .unwrap_or("HD");
    let subtitle = format!("{} · {} · ★ {:.1}", movie.year, quality, movie.rating);

    let foreground = container(
        column![
            Space::new().height(Length::Fill),
            text(movie.title.clone())
                .size(15)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(subtitle).size(12).color(theme::TEXT_SILVER),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16);

    let body: Element<'static, Message> = match poster {
        Some(handle) => stack![
            image(handle)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::card_scrim_style),
            foreground,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        None => foreground.into(),
    };

    button(container(body).width(Length::Fill).height(Length::Fill).clip(true))
        .width(Length::Fixed(250.0))
        .height(Length::Fixed(146.0))
        .padding(0)
        .style(theme::movie_art_card_style(primary_rgb, accent_rgb))
        .on_press(Message::OpenDetail(movie.id.clone()))
        .into()
}

pub fn progress_movie_card(
    progress: &WatchProgress,
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    poster: Option<image::Handle>,
) -> Element<'static, Message> {
    let subtitle = format!("{} · {}", progress.remaining_label(), progress.quality);
    let foreground = container(
        column![
            Space::new().height(Length::Fill),
            text(progress.title.clone())
                .size(15)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            text(subtitle).size(12).color(theme::TEXT_SILVER),
            Space::new().height(6),
            progress_bar(progress.progress_ratio(), 3.0, theme::ACCENT),
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16);

    let body: Element<'static, Message> = match poster {
        Some(handle) => stack![
            image(handle)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::card_scrim_style),
            foreground,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        None => foreground.into(),
    };

    button(container(body).width(Length::Fill).height(Length::Fill).clip(true))
        .width(Length::Fixed(250.0))
        .height(Length::Fixed(146.0))
        .padding(0)
        .style(theme::movie_art_card_style(primary_rgb, accent_rgb))
        .on_press(Message::OpenPlayer(progress.movie_id.clone()))
        .into()
}
