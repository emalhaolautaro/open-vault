use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length};
use openvault_core::models::{Movie, SubtitleTrack};
use openvault_core::services::AppServices;

use crate::components::cards::{action_btn, progress_bar};
use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::theme;

pub struct PlayerViewState<'a> {
    pub movie: Option<&'a Movie>,
    pub selected_quality_idx: usize,
    pub playing: bool,
    pub pos_secs: u64,
    pub sub_menu_open: bool,
    pub active_sub: Option<&'a str>,
    pub is_fullscreen: bool,
}

pub fn view(services: &AppServices, state: PlayerViewState<'_>) -> Element<'static, Message> {
    let (title, quality, duration_secs, subs) = match state.movie {
        Some(m) => {
            let q = m
                .sources
                .get(state.selected_quality_idx)
                .or_else(|| m.sources.first())
                .map(|s| s.quality.clone())
                .unwrap_or_else(|| "1080p".to_string());
            let dur = u64::from(m.runtime_mins).saturating_mul(60).max(1);
            (m.title.clone(), q, dur, services.subtitles.available_for(&m.imdb_code))
        }
        None => ("Reproducción".to_string(), "1080p".to_string(), 7200, Vec::new()),
    };

    let top_bar = container(
        row![
            action_btn(Icon::ArrowLeft, "Volver", false, Message::GoBack),
            column![
                text(title).size(16).color(theme::TEXT_PRIMARY),
                text(format!("{quality} · Stream directo")).size(12).color(theme::ACCENT),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(14)
    .style(theme::player_overlay_style);

    let active_lang = state
        .active_sub
        .and_then(|id| subs.iter().find(|t| t.id == id).map(|t| t.language.clone()));

    let caption: Element<'static, Message> = match active_lang {
        Some(lang) => container(
            text(format!("[{lang}] \"El desierto no perdona a los indecisos.\""))
                .size(18)
                .color(theme::TEXT_PRIMARY),
        )
        .padding([8, 18])
        .style(theme::player_overlay_style)
        .into(),
        None => Space::new().height(0).into(),
    };

    let center_stage = column![
        Space::new().height(Length::Fill),
        text(if state.playing { "Reproduciendo flujo de video..." } else { "En pausa" })
            .size(16)
            .color(theme::TEXT_MUTED),
        Space::new().height(Length::Fill),
        caption,
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center);

    let mut layout = column![top_bar, center_stage].spacing(12);
    if state.sub_menu_open {
        layout = layout.push(subtitle_popover(&subs, state.active_sub));
    }
    layout = layout.push(controls_bar(
        state.playing,
        state.pos_secs,
        duration_secs,
        state.sub_menu_open,
        state.is_fullscreen,
    ));

    container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(20)
        .style(theme::player_canvas_style)
        .into()
}

fn subtitle_popover(subs: &[SubtitleTrack], active_sub: Option<&str>) -> Element<'static, Message> {
    let mut list = column![text("Subtítulos").size(13).color(theme::ACCENT)].spacing(6);
    list = list.push(
        button(text("Desactivados").size(13).color(theme::TEXT_PRIMARY))
            .width(Length::Fill)
            .padding([8, 12])
            .style(theme::quality_button_style(active_sub.is_none()))
            .on_press(Message::PlayerSelectSub(None)),
    );

    for track in subs {
        let selected = active_sub == Some(track.id.as_str());
        list = list.push(
            button(text(format!("{} · {}", track.language, track.source)).size(13).color(theme::TEXT_PRIMARY))
                .width(Length::Fill)
                .padding([8, 12])
                .style(theme::quality_button_style(selected))
                .on_press(Message::PlayerSelectSub(Some(track.id.clone()))),
        );
    }

    row![
        Space::new().width(Length::Fill),
        container(list).width(Length::Fixed(280.0)).padding(14).style(theme::player_overlay_style),
    ]
    .width(Length::Fill)
    .into()
}

fn controls_bar(
    playing: bool,
    pos: u64,
    dur: u64,
    sub_open: bool,
    is_fullscreen: bool,
) -> Element<'static, Message> {
    let ratio = (pos as f32 / dur.max(1) as f32).clamp(0.0, 1.0);
    let buffer_ratio = (ratio + 0.14).clamp(0.0, 1.0);
    let (play_icon, play_label) = if playing { (Icon::Pause, "Pausar") } else { (Icon::Play, "Reproducir") };

    let sub_btn = button(
        row![
            icon(Icon::Subtitles, 15.0, if sub_open { theme::ACCENT } else { theme::TEXT_PRIMARY }),
            text("Subtítulos").size(13).color(theme::TEXT_PRIMARY),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 14])
    .style(theme::quality_button_style(sub_open))
    .on_press(Message::PlayerToggleSubMenu);

    let fs_icon = if is_fullscreen { Icon::Minimize } else { Icon::Maximize };
    let fs_color = if is_fullscreen { theme::ACCENT } else { theme::TEXT_PRIMARY };
    let fs_btn = button(icon(fs_icon, 16.0, fs_color))
        .padding([8, 10])
        .style(theme::quality_button_style(is_fullscreen))
        .on_press(Message::ToggleFullscreen);

    container(
        column![
            progress_bar(buffer_ratio, 4.0, theme::BORDER_STRONG),
            progress_bar(ratio, 6.0, theme::ACCENT),
            row![
                action_btn(play_icon, play_label, true, Message::PlayerTogglePlay),
                button(text("-10s").size(13).color(theme::TEXT_PRIMARY))
                    .padding([8, 12])
                    .style(theme::secondary_button_style)
                    .on_press(Message::PlayerSeekRelative(-10)),
                button(text("+10s").size(13).color(theme::TEXT_PRIMARY))
                    .padding([8, 12])
                    .style(theme::secondary_button_style)
                    .on_press(Message::PlayerSeekRelative(10)),
                text(format!("{} / {}", format_time(pos), format_time(dur)))
                    .size(13)
                    .color(theme::TEXT_SILVER),
                Space::new().width(Length::Fill),
                sub_btn,
                fs_btn,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(16)
    .style(theme::player_overlay_style)
    .into()
}

fn format_time(total_secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", total_secs / 3600, (total_secs % 3600) / 60, total_secs % 60)
}
