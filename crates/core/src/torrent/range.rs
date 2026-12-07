use axum::http::{HeaderMap, header};
use std::path::Path;
use subtle::ConstantTimeEq;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeError {
    InvalidSyntax,
    Unsatisfiable,
}

/// Parses an HTTP `Range: bytes=...` header against `total_len`, returning inclusive `(start, end)`.
pub fn parse_byte_range(header: &str, total_len: u64) -> Result<(u64, u64), RangeError> {
    let spec = header.trim().strip_prefix("bytes=").ok_or(RangeError::InvalidSyntax)?;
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
            (start < total_len).then(|| (start, total_len - 1)).ok_or(RangeError::Unsatisfiable)
        }
        (start_s, end_s) => {
            let start: u64 = start_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            let end: u64 = end_s.parse().map_err(|_| RangeError::InvalidSyntax)?;
            (start <= end && start < total_len)
                .then(|| (start, end.min(total_len - 1)))
                .ok_or(RangeError::Unsatisfiable)
        }
    }
}

pub(crate) fn generate_session_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("CSPRNG token generation failed: {e}"))?;
    Ok(hex::encode(bytes))
}

pub(crate) fn verify_token(expected: &str, candidate: Option<&str>) -> bool {
    let Some(cand) = candidate else { return false };
    expected.len() == cand.len() && bool::from(expected.as_bytes().ct_eq(cand.as_bytes()))
}

pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?.trim();
    let (scheme, token) = raw.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token.trim())
}

pub(crate) fn content_type_for(path: &Path) -> &'static str {
    mime_guess::from_path(path).first_raw().unwrap_or("application/octet-stream")
}
