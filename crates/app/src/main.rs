#![forbid(unsafe_code)]

mod app;
mod components;
mod message;
mod screen;
mod theme;
mod views;

use iced::{Size, Task, Theme};
use kino_core::services::AppServices;

use crate::app::KinoApp;

fn main() -> iced::Result {
    iced::application(
        || (KinoApp::new(AppServices::mock()), Task::none()),
        KinoApp::update,
        KinoApp::view,
    )
    .title(KinoApp::title)
    .theme(|_: &KinoApp| Theme::Dark)
    .window_size(Size::new(1280.0, 800.0))
    .run()
}
