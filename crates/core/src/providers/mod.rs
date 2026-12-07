pub mod tmdb;
mod tmdb_dto;
mod tmdb_genres;
mod tmdb_parse;
pub mod yts;
mod yts_parse;

pub use tmdb::{TMDB_GENRES, TmdbClient};
pub use yts::YtsClient;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::{Bytes, BytesMut};

const DEFAULT_TIMEOUT_SECS: u64 = 10;
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;
pub const TMDB_IMAGE_HOST: &str = "image.tmdb.org";

/// Returns `true` only for globally routable unicast IPs (blocking loopback, RFC1918,
/// link-local, CGNAT `100.64.0.0/10`, multicast, unspecified, documentation, and IPv4-mapped IPv6).
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            let cgnat = o[0] == 100 && (o[1] & 0b1100_0000) == 64;
            let reserved = (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19 || (o[1] == 51 && o[2] == 100)))
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || o[0] == 0
                || o[0] >= 240;
            !(v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_multicast()
                || v4.is_broadcast() || v4.is_unspecified() || cgnat || reserved)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(v4));
            }
            let s = v6.segments();
            let non_global = (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x2001 && s[1] == 0x0db8);
            !(v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() || non_global)
        }
    }
}

/// Validates an external URL uses `https://`, carries no credentials, and avoids localhost or non-public IP literals.
pub fn validate_https_public_url(url_str: &str) -> Result<url::Url, String> {
    let parsed = url::Url::parse(url_str.trim()).map_err(|e| format!("invalid URL: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("only https:// URLs are permitted".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL credentials are not permitted".to_string());
    }
    match parsed.host() {
        Some(url::Host::Ipv4(v4)) if !is_public_ip(IpAddr::V4(v4)) => Err(format!("SSRF blocked: {v4}")),
        Some(url::Host::Ipv6(v6)) if !is_public_ip(IpAddr::V6(v6)) => Err(format!("SSRF blocked: {v6}")),
        Some(url::Host::Domain(d)) => {
            let lower = d.trim_end_matches('.').to_ascii_lowercase();
            if lower.is_empty() || lower == "localhost" || lower.ends_with(".localhost") {
                return Err("SSRF blocked: localhost host is forbidden".to_string());
            }
            Ok(parsed)
        }
        Some(_) => Ok(parsed),
        None => Err("URL missing host".to_string()),
    }
}

pub fn extract_host(url_str: &str) -> Option<String> {
    url::Url::parse(url_str.trim()).ok()?.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase())
}

/// Validates IMDb IDs against `^tt\d{7,10}$`.
pub fn validate_imdb_code(code: &str) -> Result<&str, String> {
    let trimmed = code.trim();
    let digits = trimmed.strip_prefix("tt").ok_or_else(|| "invalid IMDb code: expected 'tt' prefix".to_string())?;
    if !(7..=10).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid IMDb code: expected ^tt\\d{7,10}$".to_string());
    }
    Ok(trimmed)
}

/// Validates TMDB numeric IDs against `^\d+$`.
pub fn validate_tmdb_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 15 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid TMDB ID: expected numeric digits only".to_string());
    }
    Ok(trimmed)
}

struct PublicOnlyDnsResolver;

impl reqwest::dns::Resolve for PublicOnlyDnsResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let lower = host.trim_end_matches('.').to_ascii_lowercase();
            if lower == "localhost" || lower.ends_with(".localhost") {
                return Err("SSRF blocked: localhost DNS resolution forbidden".into());
            }
            if let Ok(ip) = host.parse::<IpAddr>() {
                if !is_public_ip(ip) {
                    return Err(format!("SSRF blocked: non-public IP {ip}").into());
                }
                let addrs: reqwest::dns::Addrs = Box::new(std::iter::once(SocketAddr::new(ip, 0)));
                return Ok(addrs);
            }
            let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            if resolved.is_empty() || resolved.iter().any(|a| !is_public_ip(a.ip())) {
                return Err(format!("SSRF blocked: {host} resolved to non-public address").into());
            }
            let addrs: reqwest::dns::Addrs = Box::new(resolved.into_iter());
            Ok(addrs)
        })
    }
}

pub fn build_http_client() -> Result<reqwest::Client, String> {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("too many redirects");
        }
        if let Err(err) = validate_https_public_url(attempt.url().as_str()) {
            return attempt.error(err);
        }
        attempt.follow()
    });
    reqwest::Client::builder()
        .https_only(true)
        .dns_resolver(Arc::new(PublicOnlyDnsResolver))
        .redirect(redirect_policy)
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .user_agent("OpenVault/0.3")
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))
}

fn is_allowed_image_host(host: &str, allowed_hosts: &[&str]) -> bool {
    let clean = host.trim_end_matches('.');
    clean.eq_ignore_ascii_case(TMDB_IMAGE_HOST)
        || allowed_hosts
            .iter()
            .map(|h| h.trim().trim_end_matches('.'))
            .any(|allowed| !allowed.is_empty() && clean.eq_ignore_ascii_case(allowed))
}

pub async fn fetch_image_bytes(
    client: &reqwest::Client,
    url: &str,
    allowed_hosts: &[&str],
) -> Result<Bytes, String> {
    let parsed = validate_https_public_url(url)?;
    let host = parsed.host_str().ok_or_else(|| "image URL missing host".to_string())?;
    if !is_allowed_image_host(host, allowed_hosts) {
        return Err(format!("image host '{host}' is not in the allowlist"));
    }

    let mut response = client
        .get(parsed)
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| format!("image request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("image request returned HTTP {}", response.status()));
    }
    let final_host = response.url().host_str().unwrap_or("");
    if !is_allowed_image_host(final_host, allowed_hosts) {
        return Err(format!("redirected image host '{final_host}' is not allowed"));
    }
    if response.content_length().is_some_and(|len| len > MAX_IMAGE_BYTES as u64) {
        return Err("image exceeds 16 MiB safety limit".to_string());
    }

    let mut buf = BytesMut::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| format!("failed reading image: {e}"))? {
        if buf.len() + chunk.len() > MAX_IMAGE_BYTES {
            return Err("image body exceeded 16 MiB safety limit".to_string());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf.freeze())
}
