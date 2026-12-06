use std::collections::HashSet;
use std::path::Path;

use crate::subtitles::decode::sanitize_filename_segment;
use crate::subtitles::yify::YifySubtitleClient;

/// Maps common YIFY language names to clean ISO codes, falling back to a sanitized lowercase segment.
pub fn language_code(language: &str) -> String {
    let lower = language.trim().to_ascii_lowercase();
    match lower.as_str() {
        "spanish" => "es".to_string(),
        "english" => "en".to_string(),
        "portuguese" | "brazilian portuguese" => "pt".to_string(),
        "french" => "fr".to_string(),
        "german" => "de".to_string(),
        "italian" => "it".to_string(),
        "japanese" => "ja".to_string(),
        "korean" => "ko".to_string(),
        _ => {
            let cleaned: String = lower
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                .collect();
            let trimmed = cleaned.trim_matches('_');
            if trimmed.is_empty() {
                "und".to_string()
            } else {
                trimmed.chars().take(32).collect()
            }
        }
    }
}

/// Downloads up to `max_langs` subtitles for `imdb_code` sequentially into `target_dir`
/// as `<video_stem>.<lang_code>.srt`, prioritizing Spanish first and English second.
pub async fn download_all_for_movie(
    base_url: &str,
    imdb_code: &str,
    target_dir: &Path,
    video_stem: &str,
    max_langs: usize,
) -> Result<usize, String> {
    if max_langs == 0 {
        return Ok(0);
    }
    let clean_stem = Path::new(video_stem)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('\\') && *s != "." && *s != "..")
        .ok_or_else(|| "invalid video stem for subtitles".to_string())?;

    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("failed to create subtitle target directory: {e}"))?;

    let client = YifySubtitleClient::new(base_url)?;
    let mut entries = client.list_for_imdb(imdb_code).await?;
    entries.sort_by_key(|e| match language_code(&e.language).as_str() {
        "es" => 0u8,
        "en" => 1u8,
        _ => 2u8,
    });

    let mut seen = HashSet::new();
    let mut selected = Vec::new();
    for entry in entries {
        let Ok(code) = sanitize_filename_segment(&language_code(&entry.language)) else {
            continue;
        };
        if seen.insert(code.clone()) {
            selected.push((code, entry.download_url));
            if selected.len() >= max_langs {
                break;
            }
        }
    }

    let mut saved = 0usize;
    for (code, url) in selected {
        let Ok(srt_utf8) = client.download_srt(&url).await else {
            continue;
        };
        let path = target_dir.join(format!("{clean_stem}.{code}.srt"));
        if std::fs::write(&path, srt_utf8.as_bytes()).is_ok() {
            saved += 1;
        }
    }
    Ok(saved)
}
