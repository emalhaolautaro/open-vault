use std::collections::HashSet;
use std::path::Path;

use tokio::task::JoinSet;

use crate::subtitles::decode::sanitize_filename_segment;
use crate::subtitles::opensubtitles::{OpenSubtitlesClient, OpenSubtitlesQuery};
use crate::subtitles::yify::{SubtitleEntry, YifySubtitleClient};

pub const MAX_SUBTITLE_LANGUAGES: usize = 64;
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
const MISSING_SUBTITLES_URL_MSG: &str = "Configurá la URL de subtítulos en Ajustes";

fn is_opensubtitles_url(base_url: &str) -> bool {
    let lower = base_url.trim().to_ascii_lowercase();
    lower.contains("strem.io") || lower.contains("opensubtitles")
}

/// Maps common language names to clean ISO codes, falling back to a sanitized lowercase segment.
pub fn language_code(language: &str) -> String {
    let lower = language.trim().to_ascii_lowercase();
    match lower.as_str() {
        "spanish" => return "es".to_string(),
        "english" => return "en".to_string(),
        "portuguese" | "brazilian portuguese" => return "pt".to_string(),
        "french" => return "fr".to_string(),
        "german" => return "de".to_string(),
        "italian" => return "it".to_string(),
        "japanese" => return "ja".to_string(),
        "korean" => return "ko".to_string(),
        _ => {}
    }
    let cleaned: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "und".to_string() } else { trimmed.chars().take(32).collect() }
}

/// Lists available subtitles for `imdb_code` using strictly the configured `base_url`.
pub async fn list_subtitles_for_imdb(
    base_url: &str,
    imdb_code: &str,
) -> Result<Vec<SubtitleEntry>, String> {
    let url = base_url.trim();
    if url.is_empty() {
        return Err(MISSING_SUBTITLES_URL_MSG.to_string());
    }
    if is_opensubtitles_url(url) {
        OpenSubtitlesClient::new(url)?.list_for_imdb(imdb_code).await
    } else {
        YifySubtitleClient::new(url)?.list_for_imdb(imdb_code).await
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
            if selected.len() >= max_langs {
                break;
            }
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
    async fn download_srt(&self, url: &str) -> Result<String, String> {
        match self {
            Self::OpenSubtitles(c) => c.download_srt(url).await,
            Self::Yify(c) => c.download_srt(url).await,
        }
    }
}

async fn save_batch_concurrent(
    downloader: SubDownloader,
    target_dir: &Path,
    stem: &str,
    items: Vec<(String, String)>,
) -> Result<usize, String> {
    let mut set: JoinSet<Result<(), String>> = JoinSet::new();
    let (mut saved, mut last_err) = (0usize, None);
    let record = |res: Result<Result<(), String>, tokio::task::JoinError>,
                  saved: &mut usize,
                  last_err: &mut Option<String>| match res {
        Ok(Ok(())) => *saved += 1,
        Ok(Err(e)) => *last_err = Some(e),
        Err(e) => *last_err = Some(format!("subtitle task failed: {e}")),
    };

    for (code, sub_url) in items {
        if set.len() >= MAX_CONCURRENT_DOWNLOADS
            && let Some(res) = set.join_next().await
        {
            record(res, &mut saved, &mut last_err);
        }
        let dl = downloader.clone();
        let path = target_dir.join(format!("{stem}.{code}.srt"));
        set.spawn(async move {
            let srt_utf8 = dl.download_srt(&sub_url).await?;
            tokio::fs::write(&path, srt_utf8.as_bytes())
                .await
                .map_err(|e| format!("failed to write subtitle file: {e}"))
        });
    }
    while let Some(res) = set.join_next().await {
        record(res, &mut saved, &mut last_err);
    }
    if saved == 0 && let Some(err) = last_err {
        return Err(err);
    }
    Ok(saved)
}

#[allow(clippy::too_many_arguments)]
async fn download_matched_batch(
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
    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("failed to create subtitle target directory: {e}"))?;

    if is_opensubtitles_url(url) {
        let client = OpenSubtitlesClient::new(url)?;
        let query = OpenSubtitlesQuery {
            imdb_code, video_hash, video_size, filename, max_per_lang: 1,
        };
        let items = select_entries(client.list_for_query(query).await?, max_langs);
        return save_batch_concurrent(SubDownloader::OpenSubtitles(client), target_dir, stem, items).await;
    }

    let client = YifySubtitleClient::new(url)?;
    let entries = client.list_for_imdb_with_format(imdb_code, filename).await?;
    let items = select_entries(entries, max_langs);
    save_batch_concurrent(SubDownloader::Yify(client), target_dir, stem, items).await
}

/// Downloads up to `max_langs` subtitles for `imdb_code` concurrently into `target_dir`
/// as `<video_stem>.<lang_code>.srt`, prioritizing Spanish first and English second.
pub async fn download_all_for_movie(
    base_url: &str,
    imdb_code: &str,
    target_dir: &Path,
    video_stem: &str,
    max_langs: usize,
) -> Result<usize, String> {
    if max_langs == 0 { return Ok(0); }
    let clean_stem = Path::new(video_stem)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('\\') && *s != "." && *s != "..")
        .ok_or_else(|| "invalid video stem for subtitles".to_string())?;
    download_matched_batch(
        base_url, imdb_code, None, None, Some(clean_stem), target_dir, clean_stem, max_langs,
    ).await
}

/// Downloads format/hash-matched subtitles for all available languages into `target_dir`
/// as `stream.<lang_code>.srt` using bounded concurrency.
pub async fn download_stream_subtitles(
    base_url: &str,
    imdb_code: &str,
    video_hash: Option<&str>,
    video_size: Option<u64>,
    filename: Option<&str>,
    target_dir: &Path,
) -> Result<usize, String> {
    download_matched_batch(
        base_url, imdb_code, video_hash, video_size, filename,
        target_dir, "stream", MAX_SUBTITLE_LANGUAGES,
    ).await
}
