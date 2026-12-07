use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use url::Url;

use crate::torrent::security::validate_info_hash;

const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "https://tracker.tamersunion.org:443/announce",
];

const RFC3986_UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Builds a validated magnet URI from a v1/v2 info hash and display title,
/// appending curated public UDP/HTTPS trackers.
pub fn build_magnet(info_hash: &str, title: &str) -> Result<String, String> {
    let hash = validate_info_hash(info_hash)?;
    let xt_prefix = if hash.len() == 64 { "urn:btmh:1220" } else { "urn:btih:" };

    let mut uri = format!(
        "magnet:?xt={xt_prefix}{hash}&dn={}",
        utf8_percent_encode(title, RFC3986_UNRESERVED)
    );
    for tracker in DEFAULT_TRACKERS {
        let valid = Url::parse(tracker).map_err(|e| format!("invalid tracker URL: {e}"))?;
        uri.push_str("&tr=");
        uri.push_str(&utf8_percent_encode(valid.as_str(), RFC3986_UNRESERVED).to_string());
    }
    Url::parse(&uri).map(|u| u.into()).map_err(|e| format!("invalid magnet URI: {e}"))
}
