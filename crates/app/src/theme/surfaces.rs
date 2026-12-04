use iced::gradient;
use iced::widget::container;
use iced::{Background, Border, Color, Degrees, Shadow, Theme, Vector};

use super::palette::{
    ACCENT, BG_CANVAS, BG_PLAYER, BG_SIDEBAR, SURFACE_CLEAN, mix_color, rgb_to_color,
};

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

pub fn hero_scrim_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(205.0))
        .add_stop(0.0, Color::from_rgba8(11, 11, 15, 0.20))
        .add_stop(0.48, Color::from_rgba8(11, 11, 15, 0.72))
        .add_stop(0.80, Color::from_rgba8(11, 11, 15, 0.95))
        .add_stop(1.0, BG_CANVAS);

    container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border::default(),
        ..Default::default()
    }
}

pub fn card_scrim_style(_theme: &Theme) -> container::Style {
    let grad = gradient::Linear::new(Degrees(180.0))
        .add_stop(0.0, Color::from_rgba8(11, 11, 15, 0.12))
        .add_stop(0.42, Color::from_rgba8(11, 11, 15, 0.48))
        .add_stop(0.76, Color::from_rgba8(11, 11, 15, 0.90))
        .add_stop(1.0, Color::from_rgba8(11, 11, 15, 0.96));

    container::Style {
        background: Some(Background::Gradient(grad.into())),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: 12.0.into() },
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
            Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.62), offset: Vector::new(0.0, 14.0), blur_radius: 26.0 }
        } else {
            Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.35), offset: Vector::new(2.0, 6.0), blur_radius: 10.0 }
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
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.55), offset: Vector::new(0.0, 6.0), blur_radius: 14.0 },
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
