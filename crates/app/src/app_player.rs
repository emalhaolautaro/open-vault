use crate::app::OpenVaultApp;
use crate::screen::Screen;

impl OpenVaultApp {
    pub(crate) fn open_player(&mut self, id: String) {
        if self.screen != Screen::Player {
            self.previous_screen = self.screen;
        }
        self.player_pos_secs = self
            .services
            .library
            .continue_watching()
            .into_iter()
            .find(|p| p.movie_id == id)
            .map(|p| p.position_secs)
            .unwrap_or(0);

        self.player_active_sub = self.find_movie(&id).and_then(|movie| {
            self.services
                .subtitles
                .available_for(&movie.imdb_code)
                .into_iter()
                .find(|t| t.active)
                .map(|t| t.id)
        });

        self.selected_movie_id = Some(id);
        self.player_playing = true;
        self.player_sub_menu_open = false;
        self.screen = Screen::Player;
    }

    pub(crate) fn seek_relative(&mut self, delta: i64) {
        let max_secs = self
            .selected_movie_id
            .as_deref()
            .and_then(|id| self.find_movie(id))
            .map(|m| u64::from(m.runtime_mins).saturating_mul(60))
            .unwrap_or(7200);

        let next = if delta >= 0 {
            self.player_pos_secs.saturating_add(delta as u64)
        } else {
            self.player_pos_secs.saturating_sub(delta.unsigned_abs())
        };
        self.player_pos_secs = next.min(max_secs);
    }
}
