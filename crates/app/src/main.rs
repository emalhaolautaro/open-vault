#![forbid(unsafe_code)]

mod app;
mod app_actions;
mod app_catalog;
mod app_player;
mod app_view;
mod components;
mod image_store;
mod message;
mod screen;
mod tasks;
mod theme;
mod views;

use iced::{Size, Theme};
use kino_core::services::AppServices;

use crate::app::KinoApp;

fn main() -> iced::Result {
    iced::application(
        || KinoApp::boot(AppServices::live_with_fallback()),
        KinoApp::update,
        KinoApp::view,
    )
    .title(KinoApp::title)
    .subscription(KinoApp::subscription)
    .theme(|_: &KinoApp| Theme::Dark)
    .window_size(Size::new(1280.0, 800.0))
    .run()
}
