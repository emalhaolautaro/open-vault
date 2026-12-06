use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::Deserialize;

use crate::subtitles::decode::sanitize_filename_segment;
use crate::subtitles::hash::subtitle_release_rank;
use crate::subtitles::yify::SubtitleEntry;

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

fn map_iso_639_2(code: &str) -> String {
    match code.trim().to_ascii_lowercase().as_str() {
        "spa" => "Spanish".into(),
        "eng" => "English".into(),
        "por" | "pob" => "Portuguese".into(),
        "fre" | "fra" => "French".into(),
        "ger" | "deu" => "German".into(),
        "ita" => "Italian".into(),
        "jpn" => "Japanese".into(),
        "kor" => "Korean".into(),
        other => {
            let mut chars = other.chars();
            chars
                .next()
                .map(|c| format!("{}{}", c.to_ascii_uppercase(), chars.as_str()))
                .unwrap_or_default()
        }
    }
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
        let language = map_iso_639_2(&raw.lang);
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
            SubtitleEntry {
                id,
                language,
                download_url: url,
            },
        ));
    }
    candidates.sort_by(|a, b| (a.0, &a.1, a.2, a.3).cmp(&(b.0, &b.1, b.2, b.3)));

    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut seen_urls = HashSet::new();
    let mut entries = Vec::new();
    for (_, lang_lower, _, _, entry) in candidates {
        if !seen_urls.insert(entry.download_url.clone()) {
            continue;
        }
        let count = counts.entry(lang_lower).or_insert(0);
        if *count >= max_per_lang {
            continue;
        }
        *count += 1;
        entries.push(entry);
    }
    Ok(entries)
}

fn sanitize_query_filename(raw: &str) -> Option<String> {
    let base = Path::new(raw).file_name()?.to_str()?;
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '.'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    (!trimmed.is_empty()).then(|| trimmed.chars().take(160).collect())
}

pub fn build_query_url(base_url: &str, query: OpenSubtitlesQuery<'_>) -> Result<String, String> {
    let safe_imdb = sanitize_filename_segment(query.imdb_code)?;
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
    if let Some(name) = query.filename.and_then(sanitize_query_filename) {
        parts.push(format!("filename={name}"));
    }
    if parts.is_empty() {
        Ok(format!("{base_url}/subtitles/movie/{safe_imdb}.json"))
    } else {
        Ok(format!(
            "{base_url}/subtitles/movie/{safe_imdb}/{}.json",
            parts.join("&")
        ))
    }
}
