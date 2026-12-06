use std::collections::hash_map::RandomState;
use std::fmt::Write as _;
use std::hash::{BuildHasher, Hasher};
use std::io::Read as _;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeError {
    InvalidSyntax,
    Unsatisfiable,
}

/// Parses an HTTP `Range: bytes=...` header against `total_len`, returning inclusive `(start, end)`.
pub fn parse_byte_range(header: &str, total_len: u64) -> Result<(u64, u64), RangeError> {
    let spec = header
        .trim()
        .strip_prefix("bytes=")
        .ok_or(RangeError::InvalidSyntax)?;

    if spec.contains(',') || spec.is_empty() {
        return Err(RangeError::InvalidSyntax);
    }
    if total_len == 0 {
        return Err(RangeError::Unsatisfiable);
    }

    let (start_str, end_str) = spec.split_once('-').ok_or(RangeError::InvalidSyntax)?;
    match (start_str.trim(), end_str.trim()) {
        ("", "") => Err(RangeError::InvalidSyntax),
        ("", suffix_s) => {
            let suffix: u64 = suffix_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            if suffix == 0 {
                return Err(RangeError::Unsatisfiable);
            }
            Ok((total_len.saturating_sub(suffix), total_len - 1))
        }
        (start_s, "") => {
            let start: u64 = start_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            if start >= total_len {
                return Err(RangeError::Unsatisfiable);
            }
            Ok((start, total_len - 1))
        }
        (start_s, end_s) => {
            let start: u64 = start_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            let end: u64 = end_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            if start > end || start >= total_len {
                return Err(RangeError::Unsatisfiable);
            }
            Ok((start, end.min(total_len - 1)))
        }
    }
}

pub(crate) fn generate_session_token() -> String {
    let mut bytes = [0u8; 16];
    let urandom_ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();

    if !urandom_ok {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut h1 = RandomState::new().build_hasher();
        h1.write_u128(nanos);
        h1.write_u32(std::process::id());
        let mut h2 = RandomState::new().build_hasher();
        h2.write_u64(h1.finish());
        bytes[..8].copy_from_slice(&h1.finish().to_le_bytes());
        bytes[8..].copy_from_slice(&h2.finish().to_le_bytes());
    }

    let mut hex = String::with_capacity(32);
    for b in bytes {
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub(crate) fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mp4") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("avi") => "video/x-msvideo",
        Some("mov") => "video/quicktime",
        _ => "application/octet-stream",
    }
}
