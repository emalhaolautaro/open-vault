use iced::gradient;
use iced::widget::button;
use iced::{Background, Border, Color, Degrees, Shadow, Theme, Vector};

use super::palette::{
    ACCENT, ACCENT_HOVER, ACCENT_TINT, BG_SIDEBAR, ON_ACCENT, SURFACE_CLEAN, TEXT_PRIMARY,
    TEXT_SECONDARY, mix_color, rgb_to_color,
};

pub fn nav_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if matches!(status, button::Status::Hovered) {
            Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04)))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 8.0.into() },
            ..Default::default()
        }
    }
}

pub fn ghost_icon_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = if matches!(status, button::Status::Hovered) {
        Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.06)))
    } else {
        None
    };
    button::Style {
        background: bg,
        text_color: TEXT_SECONDARY,
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 8.0.into() },
        ..Default::default()
    }
}

pub fn primary_pill_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => ACCENT_HOVER,
        _ => ACCENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: ON_ACCENT,
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 22.0.into() },
        ..Default::default()
    }
}

pub fn circle_icon_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let bg = if active {
            Color::from_rgba(0.961, 0.620, 0.043, if hovered { 0.30 } else { 0.20 })
        } else if hovered {
            Color::from_rgba(0.051, 0.055, 0.071, 0.80)
        } else {
            Color::from_rgba(0.051, 0.055, 0.071, 0.60)
        };
        let border_color =
            if active { ACCENT } else { Color::from_rgba(1.0, 1.0, 1.0, 0.15) };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { ACCENT } else { TEXT_PRIMARY },
            border: Border { color: border_color, width: 1.0, radius: 21.0.into() },
            ..Default::default()
        }
    }
}

pub fn movie_art_card_style(
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let primary = rgb_to_color(primary_rgb);
    let accent = rgb_to_color(accent_rgb);
    let grad = gradient::Linear::new(Degrees(165.0))
        .add_stop(0.0, mix_color(primary, accent, 0.26))
        .add_stop(0.45, mix_color(primary, BG_SIDEBAR, 0.48))
        .add_stop(1.0, BG_SIDEBAR);

    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Gradient(grad.into())),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: if hovered {
                    Color::from_rgba(0.961, 0.620, 0.043, 0.60)
                } else {
                    Color::TRANSPARENT
                },
                width: if hovered { 1.5 } else { 0.0 },
                radius: 12.0.into(),
            },
            shadow: if hovered {
                Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.48),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 18.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }
}

pub fn quality_button_style(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered);
        let border_color = if selected {
            ACCENT
        } else if hovered {
            Color::from_rgba(1.0, 1.0, 1.0, 0.16)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(if selected {
                ACCENT_TINT
            } else {
                SURFACE_CLEAN
            })),
            text_color: TEXT_PRIMARY,
            border: Border {
                color: border_color,
                width: if selected { 1.5 } else if hovered { 1.0 } else { 0.0 },
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn primary_button_style(theme: &Theme, status: button::Status) -> button::Style {
    primary_pill_style(theme, status)
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.09),
        _ => SURFACE_CLEAN,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            width: 1.0,
            radius: 20.0.into(),
        },
        ..Default::default()
    }
}
