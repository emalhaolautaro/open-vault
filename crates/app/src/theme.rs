use iced::font::Weight;
use iced::gradient;
use iced::widget::{button, container, overlay, pick_list, text_input};
use iced::{Background, Border, Color, Degrees, Font, Shadow, Theme, Vector};

// Typography weights
pub const FONT_BOLD: Font = Font { weight: Weight::Bold, ..Font::DEFAULT };
pub const FONT_SEMIBOLD: Font = Font { weight: Weight::Semibold, ..Font::DEFAULT };
pub const FONT_MEDIUM: Font = Font { weight: Weight::Medium, ..Font::DEFAULT };

// ØPΞN VΛULT — Black-dominant + Electric Violet + Lavender Gray palette
pub const BG_PLAYER: Color = Color::from_rgb(0.027, 0.027, 0.039); // #07070A
pub const BG_SIDEBAR: Color = Color::from_rgb(0.031, 0.031, 0.047); // #08080C
pub const BG_CANVAS: Color = Color::from_rgb(0.043, 0.043, 0.059); // #0B0B0F
pub const SURFACE_CLEAN: Color = Color::from_rgb(0.102, 0.059, 0.180); // #1A0F2E
pub const BORDER_STRONG: Color = Color::from_rgb(0.176, 0.114, 0.290); // #2D1D4A

pub const ACCENT: Color = Color::from_rgb(0.541, 0.169, 0.886); // #8A2BE2
pub const ACCENT_HOVER: Color = Color::from_rgb(0.616, 0.294, 1.000); // #9D4BFF
pub const ACCENT_TINT: Color = Color::from_rgb(0.102, 0.059, 0.180); // #1A0F2E
pub const ON_ACCENT: Color = Color::from_rgb(0.961, 0.953, 1.000); // #F5F3FF

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.941, 0.937, 0.965); // #F0EFF6
pub const TEXT_SILVER: Color = Color::from_rgb(0.784, 0.780, 0.847); // #C8C7D8
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.627, 0.627, 0.722); // #A0A0B8
pub const TEXT_MUTED: Color = Color::from_rgb(0.396, 0.396, 0.490); // #65657D

pub fn rgb_to_color(rgb: [u8; 3]) -> Color {
    Color::from_rgb8(rgb[0], rgb[1], rgb[2])
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border::default(),
        ..Default::default()
    }
}

pub fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(BG_CANVAS)), ..Default::default() }
}

pub fn player_canvas_style(_theme: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(BG_PLAYER)), ..Default::default() }
}

pub fn player_overlay_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.051, 0.055, 0.071, 0.92))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn surface_clean_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE_CLEAN)),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 12.0.into() },
        ..Default::default()
    }
}

pub fn card_style(theme: &Theme) -> container::Style {
    surface_clean_style(theme)
}

pub fn hero_backdrop_style(
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
) -> impl Fn(&Theme) -> container::Style {
    let primary = rgb_to_color(primary_rgb);
    let accent = rgb_to_color(accent_rgb);
    let top = mix_color(mix_color(primary, accent, 0.22), BG_SIDEBAR, 0.30);
    let mid = mix_color(primary, BG_CANVAS, 0.58);
    let grad = gradient::Linear::new(Degrees(180.0))
        .add_stop(0.0, top)
        .add_stop(0.55, mid)
        .add_stop(1.0, BG_CANVAS);

    move |_theme| container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border::default(),
        ..Default::default()
    }
}

pub fn poster_style(primary: [u8; 3], accent: [u8; 3]) -> impl Fn(&Theme) -> container::Style {
    let p = rgb_to_color(primary);
    let a = rgb_to_color(accent);
    let grad = gradient::Linear::new(Degrees(160.0))
        .add_stop(0.0, mix_color(p, a, 0.25))
        .add_stop(0.55, mix_color(p, BG_SIDEBAR, 0.35))
        .add_stop(1.0, BG_SIDEBAR);

    move |_theme| container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 12.0.into() },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

pub fn badge_amber_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.961, 0.620, 0.043, 0.16))),
        border: Border {
            color: Color::from_rgba(0.961, 0.620, 0.043, 0.40),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_indicator_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if active { ACCENT } else { Color::TRANSPARENT })),
        border: Border { radius: 2.0.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn vhs_spine_style(
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    selected: bool,
) -> impl Fn(&Theme) -> container::Style {
    let primary = rgb_to_color(primary_rgb);
    let accent = rgb_to_color(accent_rgb);
    let grad = gradient::Linear::new(Degrees(90.0))
        .add_stop(0.0, mix_color(primary, Color::WHITE, 0.14))
        .add_stop(0.22, primary)
        .add_stop(0.78, mix_color(primary, BG_SIDEBAR, 0.42))
        .add_stop(1.0, mix_color(accent, BG_SIDEBAR, 0.72));

    move |_theme| container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border {
            color: if selected {
                Color::from_rgba(0.961, 0.620, 0.043, 0.75)
            } else {
                Color::TRANSPARENT
            },
            width: if selected { 1.5 } else { 0.0 },
            radius: if selected { 10.0 } else { 5.0 }.into(),
        },
        shadow: if selected {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.62),
                offset: Vector::new(0.0, 14.0),
                blur_radius: 26.0,
            }
        } else {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                offset: Vector::new(2.0, 6.0),
                blur_radius: 10.0,
            }
        },
        ..Default::default()
    }
}

pub fn shelf_plank_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(180.0))
        .add_stop(0.0, Color::from_rgb(0.11, 0.12, 0.15))
        .add_stop(1.0, Color::from_rgb(0.039, 0.043, 0.055));

    container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 4.0.into() },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn progress_track_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
        border: Border { radius: 4.0.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn progress_fill_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(color)),
        border: Border { radius: 4.0.into(), ..Default::default() },
        ..Default::default()
    }
}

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
        let border_color = if active {
            ACCENT
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.15)
        };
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
