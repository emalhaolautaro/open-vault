use crate::models::{Movie, SearchFilter, SortOrder};
use crate::providers::tmdb_dto::{
    TmdbCredits, TmdbFindResponse, TmdbImageAsset, TmdbListItem, TmdbListResponse, TmdbMovieDetails,
};
use crate::providers::tmdb_genres::normalize_genre;
pub use crate::providers::tmdb_genres::{TMDB_GENRES, genre_id_to_name, genre_name_to_id};

const TMDB_IMAGE_BASE_URL: &str = "https://image.tmdb.org/t/p";
const DEFAULT_ACCENT_RGB: [u8; 3] = [220, 175, 95];
const DEFAULT_PRIMARY_RGB: [u8; 3] = [28, 32, 42];

pub fn parse_find_response(json: &str) -> Result<Option<u64>, String> {
    let payload: TmdbFindResponse =
        serde_json::from_str(json).map_err(|e| format!("invalid TMDB find JSON: {e}"))?;
    Ok(payload.movie_results.into_iter().next().map(|m| m.id))
}

pub fn parse_movie_list(json: &str) -> Result<Vec<Movie>, String> {
    let payload: TmdbListResponse =
        serde_json::from_str(json).map_err(|e| format!("invalid TMDB list JSON: {e}"))?;
    Ok(payload.results.into_iter().map(list_item_to_movie).collect())
}

pub fn parse_movie_details(json: &str) -> Result<Movie, String> {
    let details: TmdbMovieDetails =
        serde_json::from_str(json).map_err(|e| format!("invalid TMDB details JSON: {e}"))?;
    Ok(details_to_movie(details))
}

pub fn apply_movie_details(movie: &mut Movie, json: &str) -> Result<(), String> {
    let details: TmdbMovieDetails =
        serde_json::from_str(json).map_err(|e| format!("invalid TMDB details JSON: {e}"))?;

    if let Some(imdb) = resolve_imdb_id(&details) {
        movie.imdb_code = imdb;
    }
    if let Some(director) = details.credits.as_ref().and_then(extract_director) {
        movie.director = director;
    }
    if let Some(title) = non_empty(details.title) {
        movie.title = title;
    }
    if let Some(overview) = non_empty(details.overview) {
        movie.synopsis = overview;
    }
    if let Some(runtime) = details.runtime.filter(|&r| r > 0) {
        movie.runtime_mins = runtime;
    }
    if !details.genres.is_empty() {
        movie.genres = details.genres.into_iter().map(|g| g.name).collect();
    }
    if let Some(path) = non_empty(details.poster_path) {
        movie.poster_url = Some(format!("{TMDB_IMAGE_BASE_URL}/w500{path}"));
    }
    if let Some(path) = non_empty(details.backdrop_path) {
        movie.backdrop_url = Some(format!("{TMDB_IMAGE_BASE_URL}/w1280{path}"));
    }
    if let Some(images) = details.images
        && let Some(logo_path) = pick_logo_path(&images.logos)
    {
        movie.logo_url = Some(format!("{TMDB_IMAGE_BASE_URL}/w500{logo_path}"));
    }
    Ok(())
}

pub fn filter_and_sort_movies(mut movies: Vec<Movie>, filter: &SearchFilter) -> Vec<Movie> {
    if let Some(genre) = filter.genre.as_deref().filter(|g| !g.trim().is_empty()) {
        let target = normalize_genre(genre);
        movies.retain(|m| m.genres.iter().any(|g| normalize_genre(g) == target));
    }
    match filter.sort {
        SortOrder::Seeds => {}
        SortOrder::Rating => movies.sort_by(|a, b| b.rating.total_cmp(&a.rating)),
        SortOrder::Year => movies.sort_by_key(|m| std::cmp::Reverse(m.year)),
        SortOrder::Title => movies.sort_by_key(|m| m.title.to_lowercase()),
    }
    movies
}

pub fn map_discover_sort(sort: SortOrder) -> &'static str {
    match sort {
        SortOrder::Seeds => "popularity.desc",
        SortOrder::Rating => "vote_average.desc",
        SortOrder::Year => "primary_release_date.desc",
        SortOrder::Title => "original_title.asc",
    }
}

fn list_item_to_movie(item: TmdbListItem) -> Movie {
    let genres = item.genre_ids.into_iter().filter_map(genre_id_to_name).map(str::to_string).collect();
    Movie {
        id: item.id.to_string(),
        imdb_code: String::new(),
        title: item.title,
        year: parse_year(item.release_date.as_deref()),
        rating: item.vote_average,
        runtime_mins: 0,
        director: String::new(),
        genres,
        synopsis: item.overview,
        accent_rgb: DEFAULT_ACCENT_RGB,
        primary_rgb: DEFAULT_PRIMARY_RGB,
        poster_url: non_empty(item.poster_path).map(|p| format!("{TMDB_IMAGE_BASE_URL}/w342{p}")),
        backdrop_url: non_empty(item.backdrop_path).map(|b| format!("{TMDB_IMAGE_BASE_URL}/w1280{b}")),
        logo_url: None,
        sources: Vec::new(),
    }
}

fn details_to_movie(details: TmdbMovieDetails) -> Movie {
    let imdb_code = resolve_imdb_id(&details).unwrap_or_default();
    let director = details.credits.as_ref().and_then(extract_director).unwrap_or_default();
    let logo_url = details
        .images
        .as_ref()
        .and_then(|i| pick_logo_path(&i.logos))
        .map(|p| format!("{TMDB_IMAGE_BASE_URL}/w500{p}"));

    Movie {
        id: details.id.to_string(),
        imdb_code,
        title: non_empty(details.title).unwrap_or_default(),
        year: parse_year(details.release_date.as_deref()),
        rating: details.vote_average,
        runtime_mins: details.runtime.unwrap_or(0),
        director,
        genres: details.genres.into_iter().map(|g| g.name).collect(),
        synopsis: non_empty(details.overview).unwrap_or_default(),
        accent_rgb: DEFAULT_ACCENT_RGB,
        primary_rgb: DEFAULT_PRIMARY_RGB,
        poster_url: non_empty(details.poster_path).map(|p| format!("{TMDB_IMAGE_BASE_URL}/w500{p}")),
        backdrop_url: non_empty(details.backdrop_path).map(|b| format!("{TMDB_IMAGE_BASE_URL}/w1280{b}")),
        logo_url,
        sources: Vec::new(),
    }
}

fn resolve_imdb_id(details: &TmdbMovieDetails) -> Option<String> {
    non_empty(details.imdb_id.clone())
        .or_else(|| details.external_ids.as_ref().and_then(|e| non_empty(e.imdb_id.clone())))
}

fn parse_year(release_date: Option<&str>) -> u16 {
    release_date.and_then(|d| d.get(..4)).and_then(|y| y.parse::<u16>().ok()).unwrap_or(0)
}

fn extract_director(credits: &TmdbCredits) -> Option<String> {
    credits
        .crew
        .iter()
        .find(|c| c.job.eq_ignore_ascii_case("Director") && !c.name.trim().is_empty())
        .map(|c| c.name.trim().to_string())
}

fn pick_logo_path(logos: &[TmdbImageAsset]) -> Option<&str> {
    for preferred in [Some("es"), Some("en")] {
        if let Some(asset) = logos
            .iter()
            .find(|l| l.iso_639_1.as_deref() == preferred && !l.file_path.trim().is_empty())
        {
            return Some(asset.file_path.trim());
        }
    }
    logos.iter().map(|l| l.file_path.trim()).find(|p| !p.is_empty())
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|v| (!v.trim().is_empty()).then(|| v.trim().to_string()))
}
