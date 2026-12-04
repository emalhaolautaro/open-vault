use iced::widget::{overlay, pick_list, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use super::palette::{
    ACCENT, ACCENT_TINT, BG_SIDEBAR, BORDER_STRONG, ON_ACCENT, SURFACE_CLEAN, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn floating_search_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => Color::from_rgba(1.0, 1.0, 1.0, 0.24),
        _ => Color::from_rgba(1.0, 1.0, 1.0, 0.13),
    };
    text_input::Style {
        background: Background::Color(Color::from_rgba(0.051, 0.055, 0.071, 0.60)),
        border: Border { color: border_color, width: 1.0, radius: 20.0.into() },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: ACCENT_TINT,
    }
}

pub fn input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => BORDER_STRONG,
        _ => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
    };
    text_input::Style {
        background: Background::Color(BG_SIDEBAR),
        border: Border { color: border_color, width: 1.0, radius: 10.0.into() },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: ACCENT_TINT,
    }
}

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => ACCENT,
        pick_list::Status::Active => Color::from_rgba(1.0, 1.0, 1.0, 0.08),
    };
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: TEXT_SECONDARY,
        background: Background::Color(BG_SIDEBAR),
        border: Border { color: border_color, width: 1.0, radius: 10.0.into() },
    }
}

pub fn menu_style(_theme: &Theme) -> overlay::menu::Style {
    overlay::menu::Style {
        background: Background::Color(SURFACE_CLEAN),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: ON_ACCENT,
        selected_background: Background::Color(ACCENT),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 18.0,
        },
    }
}
