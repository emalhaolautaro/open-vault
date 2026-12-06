use iced::widget::{Space, button, column, container, row, text, text_input};
use iced::{Alignment, Element, Length};
use openvault_core::config::AppConfig;

use crate::message::Message;
use crate::theme;

pub fn view<'a>(config: &'a AppConfig, status_notice: Option<&'a str>) -> Element<'a, Message> {
    let notice: Element<'a, Message> = match status_notice {
        Some(msg) => text(msg).size(13).color(theme::ACCENT).into(),
        None => Space::new().height(0).into(),
    };

    let api_card = container(
        column![
            text("Proveedores de datos (APIs)")
                .size(16)
                .font(theme::FONT_BOLD)
                .color(theme::TEXT_PRIMARY),
            labeled_input(
                "TMDB API Key — Catálogo principal, posters y backdrops",
                "Pegá tu TMDB API Key...",
                &config.tmdb_api_key,
                true,
                Message::TmdbKeyChanged,
            ),
            labeled_input(
                "Proveedor de fuentes torrent (URL base YTS / mirror)",
                "https://movies-api.accel.li/api/v2",
                &config.catalog_api_url,
                false,
                Message::CatalogUrlChanged,
            ),
            labeled_input(
                "URL base de subtítulos",
                "https://opensubtitles-v3.strem.io",
                &config.subtitles_api_url,
                false,
                Message::SubtitlesUrlChanged,
            ),
            labeled_input(
                "Carpeta de descargas offline",
                "~/Vídeos/OpenVault-Downloads",
                &config.downloads_dir,
                false,
                Message::DownloadsDirChanged,
            ),
            row![
                button(text("Guardar cambios").size(14).color(theme::ON_ACCENT))
                    .padding([10, 20])
                    .style(theme::primary_button_style)
                    .on_press(Message::SaveConfig),
                button(text("Probar conexión").size(14).color(theme::TEXT_PRIMARY))
                    .padding([10, 20])
                    .style(theme::secondary_button_style)
                    .on_press(Message::TestConnections),
                notice,
            ]
            .spacing(16)
            .align_y(Alignment::Center)
            .wrap(),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(24)
    .style(theme::card_style);

    column![
        text("Ajustes")
            .size(28)
            .font(theme::FONT_BOLD)
            .color(theme::TEXT_PRIMARY),
        text("Configuración persistida en ~/.config/open-vault/config.json (sin editar .env).")
            .size(13)
            .color(theme::TEXT_SECONDARY),
        api_card,
    ]
    .spacing(20)
    .into()
}

fn labeled_input<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    secure: bool,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        text(label).size(12).color(theme::TEXT_SILVER),
        text_input(placeholder, value)
            .secure(secure)
            .on_input(on_input)
            .padding(10)
            .style(theme::input_style),
    ]
    .spacing(10)
    .into()
}
