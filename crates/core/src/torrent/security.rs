use std::path::Path;

pub const ALLOWED_VIDEO_EXTS: &[&str] = &["mp4", "mkv", "webm", "avi", "mov"];

/// Validates a BitTorrent info hash (40-char v1 SHA-1 or 64-char v2 SHA-256 hex)
/// and returns its lowercase representation.
pub fn validate_info_hash(hash: &str) -> Result<String, String> {
    let valid_len = hash.len() == 40 || hash.len() == 64;
    if !valid_len || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid info_hash: expected 40 or 64 ASCII hex characters".to_string());
    }
    Ok(hash.to_ascii_lowercase())
}

/// Returns `true` only if `name` has an allowed video file extension (case-insensitive).
pub fn is_allowed_video_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ALLOWED_VIDEO_EXTS
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(ext))
        })
}

/// Sanitizes a movie identifier to non-empty `[a-zA-Z0-9_-]` (max 64 chars),
/// blocking path traversal (`..`, `/`, `\`).
pub fn sanitize_movie_id(id: &str) -> Result<String, String> {
    if id.is_empty() || id.len() > 64 {
        return Err("Invalid movie_id: must be 1..=64 characters".to_string());
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err("Invalid movie_id: only [a-zA-Z0-9_-] characters are allowed".to_string());
    }
    Ok(id.to_string())
}

/// Safely deletes `<downloads_root>/<movie_id>` after sanitizing `movie_id` and
/// verifying canonical path containment so `downloads_root` or outside paths
/// can never be removed.
pub fn safe_delete_download_dir(downloads_root: &Path, movie_id: &str) -> Result<(), String> {
    let clean_id = sanitize_movie_id(movie_id)?;
    let canon_root = std::fs::canonicalize(downloads_root)
        .map_err(|e| format!("Failed to canonicalize downloads_root: {e}"))?;
    let target = canon_root.join(&clean_id);

    if !target.exists() {
        return Ok(());
    }

    let canon_target = std::fs::canonicalize(&target)
        .map_err(|e| format!("Failed to canonicalize target directory: {e}"))?;

    if !canon_target.starts_with(&canon_root) || canon_target == canon_root {
        return Err("Refusing to delete path outside downloads_root".to_string());
    }

    std::fs::remove_dir_all(&canon_target)
        .map_err(|e| format!("Failed to delete download directory: {e}"))
}
