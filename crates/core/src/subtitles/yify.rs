use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Url;

use crate::subtitles::decode::{MAX_ZIP_BYTES, extract_srt_from_zip, sanitize_filename_segment};
pub use crate::subtitles::yify_parse::{
    SubtitleEntry, parse_yify_html, parse_yify_html_for_format,
};

/// Validates that `target_url` uses `https://`, contains no embedded credentials,
/// and matches the exact host and port of `base_url` (prevents SSRF).
pub fn validate_download_url(base_url: &str, target_url: &str) -> Result<(), String> {
    let base = Url::parse(base_url).map_err(|e| format!("invalid base URL: {e}"))?;
    let target = Url::parse(target_url).map_err(|e| format!("invalid target URL: {e}"))?;

    if base.scheme() != "https" || target.scheme() != "https" {
        return Err("only https:// URLs are allowed".to_string());
    }
    if !target.username().is_empty() || target.password().is_some() {
        return Err("credentials in download URL are not allowed".to_string());
    }

    let base_host = base
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| "base URL is missing a host".to_string())?;
    let target_host = target
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| "target URL is missing a host".to_string())?;

    let same_host = base_host.eq_ignore_ascii_case(target_host);
    let sub_cdn_host = target_host.eq_ignore_ascii_case(&format!("subtitles.{base_host}"));
    if (!same_host && !sub_cdn_host)
        || base.port_or_known_default() != target.port_or_known_default()
    {
        return Err(format!(
            "download host '{target_host}' does not match base host '{base_host}'"
        ));
    }

    Ok(())
}

#[derive(Debug, Clone)]
pub struct YifySubtitleClient {
    base_url: String,
    client: reqwest::Client,
}

impl YifySubtitleClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self, String> {
        let clean_base = base_url.into().trim_end_matches('/').to_string();
        validate_download_url(&clean_base, &clean_base)?;

        let redirect_base = clean_base.clone();
        let policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if validate_download_url(&redirect_base, attempt.url().as_str()).is_ok() {
                attempt.follow()
            } else {
                attempt.error("blocked redirect to untrusted URL")
            }
        });

        let client = reqwest::Client::builder()
            .user_agent("OpenVaultCinema/0.1")
            .timeout(Duration::from_secs(15))
            .redirect(policy)
            .build()
            .map_err(|e| format!("failed to build subtitle HTTP client: {e}"))?;

        Ok(Self {
            base_url: clean_base,
            client,
        })
    }

    pub async fn list_for_imdb(&self, imdb_code: &str) -> Result<Vec<SubtitleEntry>, String> {
        self.list_for_imdb_with_format(imdb_code, None).await
    }

    pub async fn list_for_imdb_with_format(
        &self,
        imdb_code: &str,
        movie_format: Option<&str>,
    ) -> Result<Vec<SubtitleEntry>, String> {
        let safe_imdb = sanitize_filename_segment(imdb_code)?;
        let url = format!("{}/movie-imdb/{safe_imdb}", self.base_url);
        validate_download_url(&self.base_url, &url)?;

        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("subtitle list request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("subtitle list returned HTTP {}", resp.status()));
        }

        let html = resp
            .text()
            .await
            .map_err(|e| format!("failed to read subtitle HTML: {e}"))?;
        Ok(parse_yify_html_for_format(&html, &self.base_url, movie_format))
    }

    pub async fn download_srt(&self, download_url: &str) -> Result<String, String> {
        validate_download_url(&self.base_url, download_url)?;

        let mut resp = self
            .client
            .get(download_url)
            .send()
            .await
            .map_err(|e| format!("subtitle download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("subtitle download returned HTTP {}", resp.status()));
        }
        if resp
            .content_length()
            .is_some_and(|n| n > MAX_ZIP_BYTES as u64)
        {
            return Err(format!("subtitle archive exceeds {MAX_ZIP_BYTES} bytes"));
        }

        let mut bytes = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("failed to read subtitle chunk: {e}"))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_ZIP_BYTES {
                return Err(format!("subtitle archive exceeds {MAX_ZIP_BYTES} bytes"));
            }
            bytes.extend_from_slice(&chunk);
        }

        extract_srt_from_zip(&bytes)
    }

    pub fn save_srt(
        dir: &Path,
        imdb_code: &str,
        lang: &str,
        srt_utf8: &str,
    ) -> Result<PathBuf, String> {
        let safe_imdb = sanitize_filename_segment(imdb_code)?;
        let safe_lang = sanitize_filename_segment(&lang.to_ascii_lowercase())?;
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create subtitle directory: {e}"))?;
        let path = dir.join(format!("{safe_imdb}_{safe_lang}.srt"));
        std::fs::write(&path, srt_utf8.as_bytes())
            .map_err(|e| format!("failed to write subtitle file: {e}"))?;
        Ok(path)
    }
}
