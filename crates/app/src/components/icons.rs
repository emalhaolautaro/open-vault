use std::sync::LazyLock;

use iced::widget::svg;
use iced::{Color, Element, Length, Theme};

use crate::message::Message;

#[derive(Debug, Clone, Copy)]
#[repr(usize)]
pub enum Icon {
    Home = 0,
    Search,
    Film,
    History,
    Download,
    Settings,
    PanelLeftClose,
    PanelLeftOpen,
    Play,
    Pause,
    Heart,
    ArrowLeft,
    Subtitles,
    Trash2,
    X,
    Maximize,
    Minimize,
}

const ICON_COUNT: usize = 17;

const ALL_ICONS: [Icon; ICON_COUNT] = [
    Icon::Home,
    Icon::Search,
    Icon::Film,
    Icon::History,
    Icon::Download,
    Icon::Settings,
    Icon::PanelLeftClose,
    Icon::PanelLeftOpen,
    Icon::Play,
    Icon::Pause,
    Icon::Heart,
    Icon::ArrowLeft,
    Icon::Subtitles,
    Icon::Trash2,
    Icon::X,
    Icon::Maximize,
    Icon::Minimize,
];

static ICON_HANDLES: LazyLock<[svg::Handle; ICON_COUNT]> =
    LazyLock::new(|| ALL_ICONS.map(|kind| svg::Handle::from_memory(kind.bytes())));

impl Icon {
    const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Home => include_bytes!("../../assets/lucide/home.svg"),
            Self::Search => include_bytes!("../../assets/lucide/search.svg"),
            Self::Film => include_bytes!("../../assets/lucide/film.svg"),
            Self::History => include_bytes!("../../assets/lucide/history.svg"),
            Self::Download => include_bytes!("../../assets/lucide/download.svg"),
            Self::Settings => include_bytes!("../../assets/lucide/settings.svg"),
            Self::PanelLeftClose => include_bytes!("../../assets/lucide/panel-left-close.svg"),
            Self::PanelLeftOpen => include_bytes!("../../assets/lucide/panel-left-open.svg"),
            Self::Play => include_bytes!("../../assets/lucide/play.svg"),
            Self::Pause => include_bytes!("../../assets/lucide/pause.svg"),
            Self::Heart => include_bytes!("../../assets/lucide/heart.svg"),
            Self::ArrowLeft => include_bytes!("../../assets/lucide/arrow-left.svg"),
            Self::Subtitles => include_bytes!("../../assets/lucide/subtitles.svg"),
            Self::Trash2 => include_bytes!("../../assets/lucide/trash-2.svg"),
            Self::X => include_bytes!("../../assets/lucide/x.svg"),
            Self::Maximize => include_bytes!("../../assets/lucide/maximize.svg"),
            Self::Minimize => include_bytes!("../../assets/lucide/minimize.svg"),
        }
    }
}

pub fn icon(kind: Icon, size: f32, color: Color) -> Element<'static, Message> {
    let handle = ICON_HANDLES[kind as usize].clone();

    svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
        .into()
}
