use std::ffi::OsStr;
use std::path::{Component, Path};

use crate::storage::SUBTITLES_DIR_NAME;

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

/// Returns `true` iff `path` is a non-empty relative path of normal segments and never targets `.ov-subs`.
pub fn is_safe_relative_torrent_path(path: &Path) -> bool {
    let mut has_seg = false;
    for comp in path.components() {
        match comp {
            Component::Normal(seg) if seg != OsStr::new(SUBTITLES_DIR_NAME) && !seg.is_empty() => {
                has_seg = true;
            }
            _ => return false,
        }
    }
    has_seg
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

/// Safely deletes `<downloads_root>/<movie_id>` after sanitizing `movie_id`, rejecting symlinks,
/// and verifying canonical path containment so `downloads_root` or outside paths can never be removed.
pub fn safe_delete_download_dir(downloads_root: &Path, movie_id: &str) -> Result<(), String> {
    let clean_id = sanitize_movie_id(movie_id)?;
    if !downloads_root.exists() {
        return Ok(());
    }
    let canon_root = std::fs::canonicalize(downloads_root)
        .map_err(|e| format!("Failed to canonicalize downloads_root: {e}"))?;
    let target = canon_root.join(&clean_id);

    let meta = match std::fs::symlink_metadata(&target) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("Failed to inspect download directory: {e}")),
    };
    if meta.file_type().is_symlink() {
        return Err("Refusing to delete symlinked download entry".to_string());
    }

    let canon_target = std::fs::canonicalize(&target)
        .map_err(|e| format!("Failed to canonicalize target directory: {e}"))?;
    if !canon_target.starts_with(&canon_root) || canon_target == canon_root {
        return Err("Refusing to delete path outside downloads_root".to_string());
    }

    std::fs::remove_dir_all(&canon_target)
        .map_err(|e| format!("Failed to delete download directory: {e}"))
}
