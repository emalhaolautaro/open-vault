use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Element, Length, Padding};

use crate::components::icons::{Icon, icon};
use crate::message::Message;
use crate::screen::Screen;
use crate::theme;

pub fn view(active: Screen, collapsed: bool) -> Element<'static, Message> {
    let width = if collapsed { 72.0 } else { 232.0 };

    let menu = column![
        brand_header(collapsed),
        Space::new().height(26),
        section_header("MENÚ", collapsed),
        nav_item("Inicio", Icon::Home, Screen::Home, active, collapsed),
        nav_item("Búsqueda", Icon::Search, Screen::Search, active, collapsed),
        Space::new().height(24),
        section_header("BIBLIOTECA", collapsed),
        nav_item(
            "Estantería VHS",
            Icon::Film,
            Screen::VhsShelf,
            active,
            collapsed,
        ),
        nav_item(
            "Seguir viendo",
            Icon::History,
            Screen::ContinueWatching,
            active,
            collapsed,
        ),
        nav_item(
            "Descargas",
            Icon::Download,
            Screen::Downloads,
            active,
            collapsed,
        ),
        Space::new().height(Length::Fill),
        section_header("SISTEMA", collapsed),
        nav_item(
            "Ajustes",
            Icon::Settings,
            Screen::Settings,
            active,
            collapsed,
        ),
    ]
    .spacing(4)
    .height(Length::Fill);

    let pad = if collapsed {
        Padding::from([20, 0])
    } else {
        Padding { top: 22.0, right: 0.0, bottom: 20.0, left: 0.0 }
    };

    container(menu)
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .padding(pad)
        .style(theme::sidebar_style)
        .into()
}

fn brand_header(collapsed: bool) -> Element<'static, Message> {
    let toggle_icon = if collapsed {
        Icon::PanelLeftOpen
    } else {
        Icon::PanelLeftClose
    };
    let toggle_btn = button(icon(toggle_icon, 16.0, theme::TEXT_SECONDARY))
        .padding(7)
        .style(theme::ghost_icon_button_style)
        .on_press(Message::ToggleSidebar);

    if collapsed {
        column![
            row![
                text("Ø").size(18).font(theme::FONT_BOLD).color(theme::TEXT_PRIMARY),
                text("V").size(18).font(theme::FONT_BOLD).color(theme::ACCENT),
            ]
            .spacing(1),
            toggle_btn,
        ]
        .width(Length::Fill)
        .spacing(12)
        .align_x(Alignment::Center)
        .into()
    } else {
        container(
            row![
                row![
                    text("ØPΞN ")
                        .size(16)
                        .font(theme::FONT_BOLD)
                        .color(theme::TEXT_PRIMARY),
                    text("V")
                        .size(16)
                        .font(theme::FONT_BOLD)
                        .color(theme::TEXT_PRIMARY),
                    text("Λ")
                        .size(16)
                        .font(theme::FONT_BOLD)
                        .color(theme::ACCENT),
                    text("ULT")
                        .size(16)
                        .font(theme::FONT_BOLD)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(0)
                .align_y(Alignment::Center),
                Space::new().width(Length::Fill),
                toggle_btn,
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 20.0 })
        .width(Length::Fill)
        .into()
    }
}

fn nav_item(
    label: &'static str,
    kind: Icon,
    target: Screen,
    active_screen: Screen,
    collapsed: bool,
) -> Element<'static, Message> {
    let is_active = active_screen == target;
    let icon_color = if is_active {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let accent_bar =
        container(Space::new().width(3).height(20)).style(theme::nav_indicator_style(is_active));

    let content: Element<'static, Message> = if collapsed {
        row![
            Space::new().width(Length::Fill),
            icon(kind, 18.0, icon_color),
            Space::new().width(Length::Fill),
            accent_bar,
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        let label_text = text(label)
            .size(14)
            .font(if is_active {
                theme::FONT_BOLD
            } else {
                theme::FONT_MEDIUM
            })
            .color(if is_active {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            });

        row![
            icon(kind, 17.0, icon_color),
            label_text,
            Space::new().width(Length::Fill),
            accent_bar,
        ]
        .spacing(13)
        .align_y(Alignment::Center)
        .into()
    };

    let item_pad = if collapsed {
        Padding { top: 10.0, right: 0.0, bottom: 10.0, left: 3.0 }
    } else {
        Padding { top: 10.0, right: 0.0, bottom: 10.0, left: 22.0 }
    };

    button(content)
        .width(Length::Fill)
        .padding(item_pad)
        .style(theme::nav_button_style(is_active))
        .on_press(Message::Navigate(target))
        .into()
}

fn section_header(title: &'static str, collapsed: bool) -> Element<'static, Message> {
    if collapsed {
        Space::new().height(8).into()
    } else {
        container(
            text(title)
                .size(10)
                .font(theme::FONT_SEMIBOLD)
                .color(theme::TEXT_MUTED),
        )
        .padding(Padding { top: 0.0, right: 16.0, bottom: 6.0, left: 22.0 })
        .into()
    }
}
