use iced::Task;
use iced::task::Handle;
use openvault_core::HttpClient;
use openvault_core::config::AppConfig;
use openvault_core::models::{Movie, SearchFilter, SortOrder, SubtitleTrack};

use crate::image_store::ImageStore;
use crate::message::Message;
use crate::movie_store::MovieStore;
use crate::screen::Screen;
use crate::tasks;

const SEARCH_DEBOUNCE_MS: u64 = 250;

#[derive(Default)]
pub struct CatalogState {
    movies: MovieStore,
    has_live_search: bool,
    loading_catalog: bool,
    loading_search: bool,
    loading_more_search: bool,
    loading_detail: bool,
    search_page: u32,
    search_filter: SearchFilter,
    search_handle: Option<Handle>,
    catalog_notice: Option<String>,
    selected_movie_id: Option<String>,
    selected_quality_idx: usize,
    detail_subtitles: Vec<SubtitleTrack>,
}

impl CatalogState {
    pub fn new_loading() -> Self {
        Self { loading_catalog: true, search_page: 1, ..Self::default() }
    }

    pub fn store(&self) -> &MovieStore { &self.movies }
    pub fn get(&self, id: &str) -> Option<&Movie> { self.movies.get(id) }
    pub fn filter(&self) -> &SearchFilter { &self.search_filter }
    pub fn loading_catalog(&self) -> bool { self.loading_catalog }
    pub fn mark_loading_catalog(&mut self) { self.loading_catalog = true; }
    pub fn loading_search(&self) -> bool { self.loading_search }
    pub fn loading_more_search(&self) -> bool { self.loading_more_search }
    pub fn has_live_search(&self) -> bool { self.has_live_search }
    pub fn loading_detail(&self) -> bool { self.loading_detail }
    pub fn catalog_notice(&self) -> Option<&str> { self.catalog_notice.as_deref() }
    pub fn selected_movie_id(&self) -> Option<&str> { self.selected_movie_id.as_deref() }
    pub fn selected_quality_idx(&self) -> usize { self.selected_quality_idx }
    pub fn select_quality(&mut self, idx: usize) { self.selected_quality_idx = idx; }
    pub fn detail_subtitles(&self) -> &[SubtitleTrack] { &self.detail_subtitles }

    pub fn apply_palette(&mut self, id: &str, primary: [u8; 3], accent: [u8; 3]) {
        self.movies.apply_palette(id, primary, accent);
    }

    pub fn on_query_changed(&mut self, q: String, http: &HttpClient, key: &str) -> Task<Message> {
        self.search_filter.query = q;
        self.schedule_search(http, key, SEARCH_DEBOUNCE_MS)
    }

    pub fn on_genre_changed(&mut self, g: String, http: &HttpClient, key: &str) -> Task<Message> {
        self.search_filter.genre = (g != "Todos").then_some(g);
        self.schedule_search(http, key, 0)
    }

    pub fn on_quality_changed(&mut self, q: String, http: &HttpClient, key: &str) -> Task<Message> {
        self.search_filter.quality = (q != "Todas").then_some(q);
        self.schedule_search(http, key, 0)
    }

    pub fn on_sort_changed(&mut self, s: SortOrder, http: &HttpClient, key: &str) -> Task<Message> {
        self.search_filter.sort = s;
        self.schedule_search(http, key, 0)
    }

    fn schedule_search(&mut self, http: &HttpClient, key: &str, debounce_ms: u64) -> Task<Message> {
        self.search_page = 1;
        self.loading_more_search = false;
        self.loading_search = true;
        let (task, handle) = tasks::search_movies_debounced(
            http.clone(),
            key.to_string(),
            self.search_filter.clone(),
            debounce_ms,
        )
        .abortable();
        self.search_handle = Some(handle.abort_on_drop());
        task
    }

    pub fn load_more(&mut self, http: &HttpClient, key: &str) -> Task<Message> {
        if self.loading_more_search || self.loading_search || key.trim().is_empty() {
            return Task::none();
        }
        self.loading_more_search = true;
        tasks::search_movies_more(
            http.clone(),
            key.to_string(),
            self.search_filter.clone(),
            self.search_page.saturating_add(1),
        )
    }

    pub fn prepare_detail(&mut self, id: &str, http: &HttpClient, cfg: &AppConfig) -> Task<Message> {
        if self.selected_movie_id.as_deref() != Some(id) {
            self.detail_subtitles.clear();
        }
        let needs = self.movies.get(id).is_none_or(|m| {
            m.runtime_mins == 0 || m.imdb_code.trim().is_empty() || m.sources.is_empty()
        }) || self.detail_subtitles.is_empty();
        let is_tmdb_id = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());

        self.selected_movie_id = Some(id.to_string());
        self.selected_quality_idx = 0;
        if needs && is_tmdb_id && !cfg.tmdb_api_key.trim().is_empty() {
            self.loading_detail = true;
            tasks::fetch_movie_details(
                http.clone(),
                cfg.tmdb_api_key.clone(),
                cfg.catalog_api_url.clone(),
                cfg.subtitles_api_url.clone(),
                id.to_string(),
            )
        } else {
            self.loading_detail = false;
            Task::none()
        }
    }

    pub fn on_catalog_loaded(
        &mut self,
        result: Result<(Vec<Movie>, Vec<Movie>), String>,
        tmdb_key: &str,
        screen: Screen,
        images: &mut ImageStore,
    ) -> (Option<String>, Task<Message>) {
        self.loading_catalog = false;
        match result {
            Ok((trending, top_rated)) if !trending.is_empty() => {
                let count = trending.len();
                self.catalog_notice = None;
                let sync_search = self.search_filter == SearchFilter::default();
                self.movies.set_catalog(trending, top_rated, sync_search);
                if sync_search {
                    self.has_live_search = true;
                    self.search_page = 1;
                }
                let t1 = images.enqueue_movies(self.movies.trending(), true);
                let t2 = images.enqueue_movies(self.movies.top_rated(), false);
                let msg = (screen == Screen::Settings)
                    .then(|| format!("Ajustes guardados · Catálogo actualizado ({count} películas)."));
                (msg, Task::batch([t1, t2]))
            }
            Ok(_) => {
                self.catalog_notice = Some("Catálogo remoto vacío".into());
                let msg = (screen == Screen::Settings)
                    .then(|| "Ajustes guardados · Sin resultados remotos.".into());
                (msg, Task::none())
            }
            Err(e) => {
                self.catalog_notice = Some(if tmdb_key.trim().is_empty() {
                    e.clone()
                } else {
                    "Sin conexión al catálogo remoto".into()
                });
                let msg = (screen == Screen::Settings).then(|| format!("Ajustes guardados · Error: {e}"));
                (msg, Task::none())
            }
        }
    }

    pub fn on_search_loaded(&mut self, res: Result<Vec<Movie>, String>, images: &mut ImageStore) -> Task<Message> {
        self.loading_search = false;
        let Ok(movies) = res else { return Task::none() };
        self.movies.set_search(movies);
        self.has_live_search = true;
        self.search_page = 1;
        images.enqueue_movies(self.movies.search_results(), false)
    }

    pub fn on_search_more_loaded(&mut self, res: Result<Vec<Movie>, String>, images: &mut ImageStore) -> Task<Message> {
        self.loading_more_search = false;
        let Ok(movies) = res.ok().filter(|v| !v.is_empty()).ok_or(()) else { return Task::none() };
        self.search_page = self.search_page.saturating_add(1);
        let added = self.movies.append_search(movies);
        images.enqueue_movies(self.movies.by_ids(&added), false)
    }

    pub fn on_details_loaded(&mut self, res: Result<(Movie, Vec<SubtitleTrack>), String>) -> Option<String> {
        self.loading_detail = false;
        let Ok((detailed, subtitles)) = res else { return None };
        let id = detailed.id.clone();
        if self.selected_movie_id.as_deref() == Some(id.as_str()) {
            self.detail_subtitles = subtitles;
        }
        self.movies.upsert(detailed);
        Some(id)
    }
}
