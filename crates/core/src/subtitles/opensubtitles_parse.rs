use std::collections::{HashMap, HashSet};
use std::path::Path;

use isolang::Language;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use url::Url;

use crate::subtitles::decode::sanitize_filename_segment;
use crate::subtitles::hash::subtitle_release_rank;
use crate::subtitles::resolve_language;
use crate::subtitles::yify::SubtitleEntry;

const STREMIO_FILENAME_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'.')
    .remove(b'-')
    .remove(b'_');

#[derive(Debug, Clone, Copy)]
pub struct OpenSubtitlesQuery<'a> {
    pub imdb_code: &'a str,
    pub video_hash: Option<&'a str>,
    pub video_size: Option<u64>,
    pub filename: Option<&'a str>,
    pub max_per_lang: usize,
}

#[derive(Deserialize)]
struct OpenSubtitlesResponse {
    #[serde(default)]
    subtitles: Vec<RawSubtitle>,
}

#[derive(Deserialize)]
struct RawSubtitle {
    #[serde(default)]
    id: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    m: String,
    #[serde(default, rename = "releaseFormat")]
    release_format: String,
    #[serde(default, rename = "releaseGroup")]
    release_group: String,
    #[serde(default, rename = "movieReleaseName")]
    movie_release_name: String,
    #[serde(default, rename = "subtitleFileName")]
    subtitle_file_name: String,
}

fn map_iso_language_name(code: &str) -> String {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(lang) = resolve_language(trimmed) {
        return match lang {
            Language::Ell => "Greek".to_string(),
            other => other.to_name().to_string(),
        };
    }
    let lower = trimmed.to_ascii_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|c| format!("{}{}", c.to_ascii_uppercase(), chars.as_str()))
        .unwrap_or_default()
}

pub fn parse_opensubtitles_json(body: &str) -> Result<Vec<SubtitleEntry>, String> {
    parse_opensubtitles_json_variants(body, 1)
}

pub fn parse_opensubtitles_json_variants(
    body: &str,
    max_per_lang: usize,
) -> Result<Vec<SubtitleEntry>, String> {
    let parsed: OpenSubtitlesResponse =
        serde_json::from_str(body).map_err(|e| format!("invalid opensubtitles JSON: {e}"))?;
    let mut candidates = Vec::new();
    for (idx, raw) in parsed.subtitles.into_iter().enumerate() {
        let language = map_iso_language_name(&raw.lang);
        let url = raw.url.trim().to_string();
        if language.is_empty() || url.is_empty() {
            continue;
        }
        let lang_lower = language.to_ascii_lowercase();
        let lang_rank = match lang_lower.as_str() {
            "spanish" => 0u8,
            "english" => 1u8,
            _ => 2u8,
        };
        let release_rank = subtitle_release_rank(
            &raw.m,
            &raw.release_format,
            &raw.release_group,
            &raw.movie_release_name,
            &raw.subtitle_file_name,
        );
        let id = if raw.id.trim().is_empty() {
            raw.lang.trim().to_ascii_lowercase()
        } else {
            raw.id.trim().into()
        };
        candidates.push((
            lang_rank,
            lang_lower,
            release_rank,
            idx,
            SubtitleEntry { id, language, download_url: url },
        ));
    }
    candidates.sort_by(|a, b| (a.0, &a.1, a.2, a.3).cmp(&(b.0, &b.1, b.2, b.3)));

    let (mut counts, mut seen_urls, mut entries) = (HashMap::new(), HashSet::new(), Vec::new());
    for (_, lang_lower, _, _, entry) in candidates {
        if !seen_urls.insert(entry.download_url.clone()) {
            continue;
        }
        let count = counts.entry(lang_lower).or_insert(0);
        if *count < max_per_lang {
            *count += 1;
            entries.push(entry);
        }
    }
    Ok(entries)
}

pub fn build_query_url(base_url: &str, query: OpenSubtitlesQuery<'_>) -> Result<String, String> {
    let safe_imdb = sanitize_filename_segment(query.imdb_code)?;
    let mut parsed = Url::parse(base_url.trim().trim_end_matches('/'))
        .map_err(|e| format!("invalid OpenSubtitles base URL: {e}"))?;
    let mut parts = Vec::new();
    if let Some(h) = query.video_hash.map(str::trim)
        && h.len() == 16
        && h.chars().all(|c| c.is_ascii_hexdigit())
    {
        parts.push(format!("videoHash={}", h.to_ascii_lowercase()));
    }
    if let Some(sz) = query.video_size.filter(|&sz| sz > 0) {
        parts.push(format!("videoSize={sz}"));
    }
    if let Some(base) = query.filename.and_then(|r| Path::new(r).file_name()).and_then(|n| n.to_str()) {
        let trimmed: String = base.trim_matches('.').chars().take(160).collect();
        if !trimmed.is_empty() {
            parts.push(format!("filename={}", utf8_percent_encode(&trimmed, STREMIO_FILENAME_SET)));
        }
    }
    {
        let mut segs = parsed
            .path_segments_mut()
            .map_err(|()| "OpenSubtitles base URL cannot be a base".to_string())?;
        segs.extend(["subtitles", "movie"]);
        if parts.is_empty() {
            segs.push(&format!("{safe_imdb}.json"));
        } else {
            segs.push(&safe_imdb);
            segs.push(&format!("{}.json", parts.join("&")));
        }
    }
    Ok(parsed.into())
}
