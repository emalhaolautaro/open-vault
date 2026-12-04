use iced::font::Weight;
use iced::{Color, Font};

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

pub(super) fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}
