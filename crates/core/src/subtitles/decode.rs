use std::io::{Cursor, Read};

use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1252};
use zip::ZipArchive;

pub const MAX_ZIP_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_SRT_BYTES: usize = 10 * 1024 * 1024;

/// Decodes raw subtitle bytes into UTF-8 text.
///
/// Handles UTF-8 BOM, UTF-16 LE/BE BOM, valid UTF-8, and falls back to
/// Windows-1252 (preserving Spanish characters such as `ñ`, `á`, `é`, `í`, `ó`, `ú`, `¿`, `¡`).
pub fn decode_srt_bytes(raw: &[u8]) -> String {
    if let Some(rest) = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return decode_utf8_or_win1252(rest);
    }
    if raw.starts_with(&[0xFF, 0xFE]) {
        let (decoded, _) = UTF_16LE.decode_with_bom_removal(raw);
        return decoded.into_owned();
    }
    if raw.starts_with(&[0xFE, 0xFF]) {
        let (decoded, _) = UTF_16BE.decode_with_bom_removal(raw);
        return decoded.into_owned();
    }
    decode_utf8_or_win1252(raw)
}

fn decode_utf8_or_win1252(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(valid) => valid.to_string(),
        Err(_) => {
            let (decoded, _, _) = WINDOWS_1252.decode(bytes);
            decoded.into_owned()
        }
    }
}

/// Safely extracts and decodes the first `.srt` file from a ZIP archive in memory.
///
/// Protections:
/// - Rejects compressed input larger than [`MAX_ZIP_BYTES`].
/// - Skips `__MACOSX` metadata entries and directories.
/// - Never uses archive entry paths on the filesystem (immune to Zip Slip).
/// - Enforces [`MAX_SRT_BYTES`] on both declared header size and actual decompressed
///   stream bytes via `Read::take` (immune to Zip Bombs with spoofed headers).
pub fn extract_srt_from_zip(zip_bytes: &[u8]) -> Result<String, String> {
    if zip_bytes.len() > MAX_ZIP_BYTES {
        return Err(format!(
            "zip archive exceeds maximum allowed size of {MAX_ZIP_BYTES} bytes"
        ));
    }

    let cursor = Cursor::new(zip_bytes);
    let mut archive =
        ZipArchive::new(cursor).map_err(|e| format!("failed to open zip archive: {e}"))?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| format!("failed to read zip entry {idx}: {e}"))?;

        if entry.is_dir() {
            continue;
        }

        let Ok(name) = entry.name() else {
            continue;
        };
        if is_macosx_metadata(name.as_ref()) || !name.to_ascii_lowercase().ends_with(".srt") {
            continue;
        }

        if entry.size() > MAX_SRT_BYTES as u64 {
            return Err(format!(
                "srt entry declares uncompressed size {} exceeding limit {MAX_SRT_BYTES}",
                entry.size()
            ));
        }

        let limit = (MAX_SRT_BYTES + 1) as u64;
        let mut limited = (&mut entry).take(limit);
        let mut buf = Vec::new();
        limited
            .read_to_end(&mut buf)
            .map_err(|e| format!("failed to decompress srt entry: {e}"))?;

        if buf.len() > MAX_SRT_BYTES {
            return Err(format!(
                "decompressed srt exceeds maximum allowed size of {MAX_SRT_BYTES} bytes"
            ));
        }

        return Ok(decode_srt_bytes(&buf));
    }

    Err("no .srt file found in zip archive".to_string())
}

fn is_macosx_metadata(name: &str) -> bool {
    name.split(['/', '\\'])
        .any(|segment| segment.eq_ignore_ascii_case("__MACOSX") || segment.starts_with("._"))
}

/// Validates a single filename segment so it contains only `[a-zA-Z0-9_-]`.
///
/// Rejects empty strings, `..`, path separators, dots, and whitespace.
pub fn sanitize_filename_segment(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw == ".." {
        return Err("filename segment cannot be empty or '..'".to_string());
    }
    if raw.len() > 128 {
        return Err("filename segment exceeds maximum length".to_string());
    }
    if !raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!(
            "filename segment contains disallowed characters: '{raw}'"
        ));
    }
    Ok(raw.to_string())
}
