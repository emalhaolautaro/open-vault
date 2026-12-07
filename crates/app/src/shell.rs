use iced::Task;

use crate::message::Message;
use crate::screen::Screen;

pub struct ShellState {
    screen: Screen,
    previous_screen: Screen,
    sidebar_collapsed: bool,
    is_fullscreen: bool,
    selected_vhs: usize,
    status_notice: Option<String>,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            screen: Screen::Home,
            previous_screen: Screen::Home,
            sidebar_collapsed: false,
            is_fullscreen: false,
            selected_vhs: 0,
            status_notice: None,
        }
    }
}

impl ShellState {
    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    pub fn is_fullscreen(&self) -> bool {
        self.is_fullscreen
    }

    pub fn selected_vhs(&self) -> usize {
        self.selected_vhs
    }

    pub fn status_notice(&self) -> Option<&str> {
        self.status_notice.as_deref()
    }

    pub fn set_status_notice(&mut self, notice: Option<String>) {
        self.status_notice = notice;
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    pub fn select_vhs(&mut self, idx: usize) {
        self.selected_vhs = idx;
    }

    pub fn navigate(&mut self, next: Screen) {
        self.previous_screen = self.screen;
        self.screen = next;
        self.status_notice = None;
    }

    pub fn enter_overlay(&mut self, overlay: Screen) {
        if self.screen != overlay {
            self.previous_screen = self.screen;
        }
        self.screen = overlay;
    }

    pub fn go_back(&mut self) {
        self.screen = if self.previous_screen == self.screen {
            Screen::Home
        } else {
            self.previous_screen
        };
    }

    pub fn toggle_fullscreen(&mut self) -> Task<Message> {
        self.is_fullscreen = !self.is_fullscreen;
        let next = self.is_fullscreen;
        iced::window::oldest().and_then(move |id| {
            iced::window::set_mode(
                id,
                if next { iced::window::Mode::Fullscreen } else { iced::window::Mode::Windowed },
            )
        })
    }
}
