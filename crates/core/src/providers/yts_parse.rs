use crate::models::{Movie, TorrentSource};
use serde::Deserialize;

pub fn parse_movies_response(json: &str) -> Result<Vec<Movie>, String> {
    let payload: YtsResponse =
        serde_json::from_str(json).map_err(|e| format!("invalid YTS JSON: {e}"))?;
    Ok(payload.data.movies.unwrap_or_default().into_iter().map(YtsMovie::into_movie).collect())
}

pub fn parse_sources_for_imdb(body: &str, imdb_code: &str) -> Result<Vec<TorrentSource>, String> {
    let target = imdb_code.trim();
    if target.is_empty() {
        return Ok(Vec::new());
    }

    let payload: YtsResponse =
        serde_json::from_str(body).map_err(|e| format!("invalid YTS JSON: {e}"))?;
    let Some(movie) = payload
        .data
        .movies
        .unwrap_or_default()
        .into_iter()
        .find(|m| m.imdb_code.trim().eq_ignore_ascii_case(target))
    else {
        return Ok(Vec::new());
    };

    let mut sources: Vec<TorrentSource> = movie
        .torrents
        .into_iter()
        .map(|t| TorrentSource {
            quality: t.quality,
            torrent_type: t.torrent_type,
            size: t.size,
            seeds: t.seeds,
            peers: t.peers,
            info_hash: t.hash,
        })
        .collect();

    sources.sort_by(|a, b| {
        quality_rank(&b.quality)
            .cmp(&quality_rank(&a.quality))
            .then_with(|| b.seeds.cmp(&a.seeds))
    });
    Ok(sources)
}

fn quality_rank(quality: &str) -> u32 {
    let q = quality.trim().to_ascii_lowercase();
    if q.contains("2160") || q.contains("4k") {
        4000
    } else if q.contains("1080") {
        1080
    } else if q.contains("720") {
        720
    } else if q.contains("480") {
        480
    } else if q.contains("3d") {
        300
    } else {
        q.trim_end_matches('p').parse::<u32>().unwrap_or(0)
    }
}

#[derive(Debug, Deserialize)]
struct YtsResponse {
    data: YtsData,
}

#[derive(Debug, Deserialize)]
struct YtsData {
    movies: Option<Vec<YtsMovie>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct YtsMovie {
    id: u64,
    imdb_code: String,
    title: String,
    year: u16,
    rating: f32,
    runtime: u16,
    genres: Vec<String>,
    summary: String,
    description_full: String,
    medium_cover_image: String,
    large_cover_image: String,
    background_image_original: String,
    torrents: Vec<YtsTorrent>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct YtsTorrent {
    hash: String,
    quality: String,
    #[serde(rename = "type")]
    torrent_type: String,
    seeds: u32,
    peers: u32,
    size: String,
}

impl YtsMovie {
    fn into_movie(self) -> Movie {
        let synopsis = if !self.description_full.trim().is_empty() {
            self.description_full
        } else {
            self.summary
        };
        let poster_url =
            non_empty(self.large_cover_image).or_else(|| non_empty(self.medium_cover_image));
        let sources = self
            .torrents
            .into_iter()
            .map(|t| TorrentSource {
                quality: t.quality,
                torrent_type: t.torrent_type,
                size: t.size,
                seeds: t.seeds,
                peers: t.peers,
                info_hash: t.hash,
            })
            .collect();

        Movie {
            id: format!("yts-{}", self.id),
            imdb_code: self.imdb_code,
            title: self.title,
            year: self.year,
            rating: self.rating,
            runtime_mins: self.runtime,
            director: String::new(),
            genres: self.genres,
            synopsis,
            accent_rgb: [220, 175, 95],
            primary_rgb: [28, 32, 42],
            poster_url,
            backdrop_url: non_empty(self.background_image_original),
            logo_url: None,
            sources,
        }
    }
}

fn non_empty(value: String) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
