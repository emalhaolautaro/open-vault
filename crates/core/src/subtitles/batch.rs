use std::collections::HashSet;
use std::path::{Path, PathBuf};

use tokio::task::JoinSet;

use crate::subtitles::decode::sanitize_filename_segment;
use crate::subtitles::opensubtitles::{OpenSubtitlesClient, OpenSubtitlesQuery};
use crate::subtitles::resolve_language;
use crate::subtitles::yify::{SubtitleEntry, YifySubtitleClient};

pub const MAX_SUBTITLE_LANGUAGES: usize = 64;
pub const SUBTITLES_SUBDIR: &str = ".ov-subs";
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
const MISSING_SUBTITLES_URL_MSG: &str = "Configurá la URL de subtítulos en Ajustes";

pub fn is_opensubtitles_url(base_url: &str) -> bool {
    let lower = base_url.trim().to_ascii_lowercase();
    lower.contains("strem.io") || lower.contains("opensubtitles")
}

/// Resolves the isolated `.ov-subs` directory inside `target_dir` (idempotent if already `.ov-subs`).
pub fn resolve_subtitles_dir(target_dir: &Path) -> PathBuf {
    if target_dir.file_name().and_then(|n| n.to_str()) == Some(SUBTITLES_SUBDIR) {
        target_dir.to_path_buf()
    } else {
        target_dir.join(SUBTITLES_SUBDIR)
    }
}

/// Maps any language name or ISO code to a clean ISO 639-1 (or 639-3) code via `isolang`.
pub fn language_code(language: &str) -> String {
    if let Some(lang) = resolve_language(language) {
        return lang.to_639_1().unwrap_or_else(|| lang.to_639_3()).to_string();
    }
    let cleaned: String = language
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "und".to_string() } else { trimmed.chars().take(32).collect() }
}

pub async fn list_subtitles_for_imdb(base_url: &str, imdb_code: &str) -> Result<Vec<SubtitleEntry>, String> {
    list_subtitles_internal(base_url, imdb_code, None).await
}

pub async fn list_subtitles_for_imdb_with_client(
    client: &reqwest::Client,
    base_url: &str,
    imdb_code: &str,
) -> Result<Vec<SubtitleEntry>, String> {
    list_subtitles_internal(base_url, imdb_code, Some(client)).await
}

async fn list_subtitles_internal(
    base_url: &str,
    imdb_code: &str,
    shared: Option<&reqwest::Client>,
) -> Result<Vec<SubtitleEntry>, String> {
    let url = base_url.trim();
    if url.is_empty() { return Err(MISSING_SUBTITLES_URL_MSG.to_string()); }
    match SubDownloader::build(url, shared)? {
        SubDownloader::OpenSubtitles(c) => c.list_for_imdb(imdb_code).await,
        SubDownloader::Yify(c) => c.list_for_imdb(imdb_code).await,
    }
}

fn select_entries(mut entries: Vec<SubtitleEntry>, max_langs: usize) -> Vec<(String, String)> {
    entries.sort_by(|a, b| {
        let (ca, cb) = (language_code(&a.language), language_code(&b.language));
        let prio = |c: &str| match c { "es" => 0u8, "en" => 1u8, _ => 2u8 };
        prio(&ca).cmp(&prio(&cb)).then_with(|| ca.cmp(&cb))
    });
    let (mut seen, mut selected) = (HashSet::new(), Vec::new());
    for entry in entries {
        let Ok(code) = sanitize_filename_segment(&language_code(&entry.language)) else { continue };
        if seen.insert(code.clone()) {
            selected.push((code, entry.download_url));
            if selected.len() >= max_langs { break; }
        }
    }
    selected
}

#[derive(Clone)]
enum SubDownloader {
    OpenSubtitles(OpenSubtitlesClient),
    Yify(YifySubtitleClient),
}

impl SubDownloader {
    fn build(url: &str, shared: Option<&reqwest::Client>) -> Result<Self, String> {
        if is_opensubtitles_url(url) {
            let c = match shared {
                Some(cl) => OpenSubtitlesClient::with_client(url, cl.clone())?,
                None => OpenSubtitlesClient::new(url)?,
            };
            Ok(Self::OpenSubtitles(c))
        } else {
            let c = match shared {
                Some(cl) => YifySubtitleClient::with_client(url, cl.clone())?,
                None => YifySubtitleClient::new(url)?,
            };
            Ok(Self::Yify(c))
        }
    }

    async fn download_srt(&self, url: &str) -> Result<String, String> {
        match self {
            Self::OpenSubtitles(c) => c.download_srt(url).await,
            Self::Yify(c) => c.download_srt(url).await,
        }
    }
}

async fn save_batch_concurrent(
    downloader: SubDownloader,
    subs_dir: &Path,
    stem: &str,
    items: Vec<(String, String)>,
) -> Result<usize, String> {
    let mut set: JoinSet<Result<(), String>> = JoinSet::new();
    let (mut saved, mut last_err) = (0usize, None);
    let mut collect = |res: Result<Result<(), String>, tokio::task::JoinError>| match res {
        Ok(Ok(())) => saved += 1,
        Ok(Err(e)) => last_err = Some(e),
        Err(e) => last_err = Some(format!("subtitle task failed: {e}")),
    };
    for (code, sub_url) in items {
        if set.len() >= MAX_CONCURRENT_DOWNLOADS && let Some(res) = set.join_next().await {
            collect(res);
        }
        let (dl, path) = (downloader.clone(), subs_dir.join(format!("{stem}.{code}.srt")));
        set.spawn(async move {
            let srt = dl.download_srt(&sub_url).await?;
            tokio::fs::write(&path, srt.as_bytes()).await.map_err(|e| format!("failed to write subtitle file: {e}"))
        });
    }
    while let Some(res) = set.join_next().await { collect(res); }
    if saved == 0 && let Some(err) = last_err { return Err(err); }
    Ok(saved)
}

#[allow(clippy::too_many_arguments)]
async fn download_matched_batch(
    shared: Option<&reqwest::Client>,
    base_url: &str,
    imdb_code: &str,
    video_hash: Option<&str>,
    video_size: Option<u64>,
    filename: Option<&str>,
    target_dir: &Path,
    stem: &str,
    max_langs: usize,
) -> Result<usize, String> {
    if max_langs == 0 { return Ok(0); }
    let url = base_url.trim();
    if url.is_empty() { return Err(MISSING_SUBTITLES_URL_MSG.to_string()); }
    let subs_dir = resolve_subtitles_dir(target_dir);
    std::fs::create_dir_all(&subs_dir).map_err(|e| format!("failed to create subtitle target directory: {e}"))?;
    let downloader = SubDownloader::build(url, shared)?;
    let entries = match &downloader {
        SubDownloader::OpenSubtitles(c) => {
            c.list_for_query(OpenSubtitlesQuery { imdb_code, video_hash, video_size, filename, max_per_lang: 1 }).await?
        }
        SubDownloader::Yify(c) => c.list_for_imdb_with_format(imdb_code, filename).await?,
    };
    save_batch_concurrent(downloader, &subs_dir, stem, select_entries(entries, max_langs)).await
}

fn validate_video_stem(video_stem: &str) -> Result<&str, String> {
    Path::new(video_stem).file_stem().and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('\\') && *s != "." && *s != "..")
        .ok_or_else(|| "invalid video stem for subtitles".to_string())
}

pub async fn download_all_for_movie(base_url: &str, imdb_code: &str, target_dir: &Path, video_stem: &str, max_langs: usize) -> Result<usize, String> {
    let stem = validate_video_stem(video_stem)?;
    download_matched_batch(None, base_url, imdb_code, None, None, Some(stem), target_dir, stem, max_langs).await
}

pub async fn download_all_for_movie_with_client(client: &reqwest::Client, base_url: &str, imdb_code: &str, target_dir: &Path, video_stem: &str, max_langs: usize) -> Result<usize, String> {
    let stem = validate_video_stem(video_stem)?;
    download_matched_batch(Some(client), base_url, imdb_code, None, None, Some(stem), target_dir, stem, max_langs).await
}

pub async fn download_stream_subtitles(base_url: &str, imdb_code: &str, video_hash: Option<&str>, video_size: Option<u64>, filename: Option<&str>, target_dir: &Path) -> Result<usize, String> {
    download_matched_batch(None, base_url, imdb_code, video_hash, video_size, filename, target_dir, "stream", MAX_SUBTITLE_LANGUAGES).await
}

pub async fn download_stream_subtitles_with_client(client: &reqwest::Client, base_url: &str, imdb_code: &str, video_hash: Option<&str>, video_size: Option<u64>, filename: Option<&str>, target_dir: &Path) -> Result<usize, String> {
    download_matched_batch(Some(client), base_url, imdb_code, video_hash, video_size, filename, target_dir, "stream", MAX_SUBTITLE_LANGUAGES).await
}
