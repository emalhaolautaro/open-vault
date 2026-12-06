use crate::torrent::security::validate_info_hash;

const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "https://tracker.tamersunion.org:443/announce",
];

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            let hi = (byte >> 4) & 0x0f;
            let lo = byte & 0x0f;
            out.push(hex_upper(hi));
            out.push(hex_upper(lo));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => char::from(b'0' + nibble),
        10..=15 => char::from(b'A' + (nibble - 10)),
        _ => '0',
    }
}

/// Builds a validated magnet URI from a v1/v2 info hash and display title,
/// appending curated public UDP/HTTPS trackers.
pub fn build_magnet(info_hash: &str, title: &str) -> Result<String, String> {
    let hash = validate_info_hash(info_hash)?;
    let xt_prefix = if hash.len() == 64 {
        "urn:btmh:1220"
    } else {
        "urn:btih:"
    };

    let mut uri = format!(
        "magnet:?xt={xt_prefix}{hash}&dn={}",
        percent_encode(title)
    );
    for tracker in DEFAULT_TRACKERS {
        uri.push_str("&tr=");
        uri.push_str(&percent_encode(tracker));
    }
    Ok(uri)
}
