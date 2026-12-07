use std::time::Duration;

use url::{Host, Url};

use crate::subtitles::decode::{MAX_SRT_BYTES, decode_srt_bytes};
use crate::subtitles::yify::SubtitleEntry;

pub use crate::subtitles::opensubtitles_parse::{
    OpenSubtitlesQuery, build_query_url, parse_opensubtitles_json,
    parse_opensubtitles_json_variants,
};

pub const DEFAULT_OPENSUBTITLES_URL: &str = "https://opensubtitles-v3.strem.io";

fn public_domain_host(url: &Url) -> Option<&str> {
    match url.host()? {
        Host::Domain(d)
            if !d.is_empty()
                && !d.eq_ignore_ascii_case("localhost")
                && !d.to_ascii_lowercase().ends_with(".localhost") =>
        {
            Some(d)
        }
        _ => None,
    }
}

pub fn validate_stremio_sub_url(base_url: &str, target_url: &str) -> Result<(), String> {
    let base = Url::parse(base_url).map_err(|e| format!("invalid base URL: {e}"))?;
    let target = Url::parse(target_url).map_err(|e| format!("invalid target URL: {e}"))?;
    if base.scheme() != "https" || target.scheme() != "https" {
        return Err("only https:// URLs are allowed".into());
    }
    if !target.username().is_empty() || target.password().is_some() {
        return Err("credentials in subtitle URL are not allowed".into());
    }
    let base_host = public_domain_host(&base).ok_or("base URL must use a public domain host")?;
    let target_host =
        public_domain_host(&target).ok_or("target URL must use a public domain host")?;
    let matches_base = base_host.eq_ignore_ascii_case(target_host)
        && base.port_or_known_default() == target.port_or_known_default();
    let matches_stremio = target_host.len() > ".strem.io".len()
        && target_host.to_ascii_lowercase().ends_with(".strem.io")
        && target.port_or_known_default() == Some(443);
    if !matches_base && !matches_stremio {
        return Err(format!("untrusted subtitle host '{target_host}'"));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct OpenSubtitlesClient {
    base_url: String,
    client: reqwest::Client,
}

impl OpenSubtitlesClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self, String> {
        let clean_base = base_url.into().trim().trim_end_matches('/').to_string();
        validate_stremio_sub_url(&clean_base, &clean_base)?;
        let redirect_base = clean_base.clone();
        let policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if validate_stremio_sub_url(&redirect_base, attempt.url().as_str()).is_ok() {
                attempt.follow()
            } else {
                attempt.error("blocked redirect to untrusted URL")
            }
        });
        let client = reqwest::Client::builder()
            .user_agent("OpenVaultCinema/0.3")
            .timeout(Duration::from_secs(15))
            .redirect(policy)
            .build()
            .map_err(|e| format!("failed to build OpenSubtitles client: {e}"))?;
        Ok(Self { base_url: clean_base, client })
    }

    pub fn with_client(base_url: impl Into<String>, client: reqwest::Client) -> Result<Self, String> {
        let clean_base = base_url.into().trim().trim_end_matches('/').to_string();
        validate_stremio_sub_url(&clean_base, &clean_base)?;
        Ok(Self { base_url: clean_base, client })
    }

    pub async fn list_for_imdb(&self, imdb_code: &str) -> Result<Vec<SubtitleEntry>, String> {
        self.list_for_imdb_with_size(imdb_code, None, 1).await
    }

    pub async fn list_for_imdb_with_size(
        &self,
        imdb_code: &str,
        video_size: Option<u64>,
        max_per_lang: usize,
    ) -> Result<Vec<SubtitleEntry>, String> {
        self.list_for_query(OpenSubtitlesQuery {
            imdb_code,
            video_hash: None,
            video_size,
            filename: None,
            max_per_lang,
        })
        .await
    }

    pub async fn list_for_query(
        &self,
        query: OpenSubtitlesQuery<'_>,
    ) -> Result<Vec<SubtitleEntry>, String> {
        let url = build_query_url(&self.base_url, query)?;
        validate_stremio_sub_url(&self.base_url, &url)?;
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("list failed: {e}"))?;
        validate_stremio_sub_url(&self.base_url, resp.url().as_str())?;
        if !resp.status().is_success() {
            return Err(format!("OpenSubtitles returned HTTP {}", resp.status()));
        }
        let body = resp
            .text()
            .await
            .map_err(|e| format!("failed to read JSON: {e}"))?;
        parse_opensubtitles_json_variants(&body, query.max_per_lang)
    }

    pub async fn download_srt(&self, download_url: &str) -> Result<String, String> {
        validate_stremio_sub_url(&self.base_url, download_url)?;
        let mut resp = self
            .client
            .get(download_url)
            .send()
            .await
            .map_err(|e| format!("download failed: {e}"))?;
        validate_stremio_sub_url(&self.base_url, resp.url().as_str())?;
        if !resp.status().is_success() {
            return Err(format!("subtitle download returned HTTP {}", resp.status()));
        }
        if resp.content_length().is_some_and(|n| n > MAX_SRT_BYTES as u64) {
            return Err(format!("subtitle exceeds {MAX_SRT_BYTES} bytes"));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("chunk read failed: {e}"))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_SRT_BYTES {
                return Err(format!("subtitle exceeds {MAX_SRT_BYTES} bytes"));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(decode_srt_bytes(&bytes))
    }
}
