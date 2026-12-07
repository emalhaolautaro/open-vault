#![forbid(unsafe_code)]

mod app;
mod app_actions;
mod app_catalog;
mod app_downloads;
mod app_player;
mod app_view;
mod components;
mod image_store;
mod message;
mod movie_store;
mod screen;
mod shell;
mod tasks;
mod tasks_downloads;
mod tasks_stream;
mod theme;
mod views;

use iced::{Size, Theme};
use openvault_core::services::AppServices;

use crate::app::OpenVaultApp;

fn main() -> iced::Result {
    iced::application(
        || OpenVaultApp::boot(AppServices::live_with_fallback()),
        OpenVaultApp::update,
        OpenVaultApp::view,
    )
    .title(OpenVaultApp::title)
    .subscription(OpenVaultApp::subscription)
    .theme(|_: &OpenVaultApp| Theme::Dark)
    .window_size(Size::new(1280.0, 800.0))
    .run()
}
