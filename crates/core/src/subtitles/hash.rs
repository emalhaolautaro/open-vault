use std::io::SeekFrom;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};

pub const HASH_CHUNK_SIZE: u64 = 65_536;

const BAD_RELEASE_TOKENS: &[&str] = &[
    "telesync",
    "hdcam",
    "dvdscr",
    "scr.",
    ".ts.",
    " ts ",
    "ts.srt",
    "cam.",
    ".cam",
    "cd1",
    "cd2",
    "prologue",
];

const GOOD_RELEASE_TOKENS: &[&str] = &[
    "yify",
    "yts",
    "bluray",
    "blu-ray",
    "brrip",
    "bdrip",
    "web-dl",
    "webrip",
    "1080p",
    "720p",
];

/// Computes the standard 64-bit OpenSubtitles hash from the file size plus the first and last
/// `65_536` bytes of the video file.
pub fn compute_opensubtitles_hash_from_chunks(
    file_size: u64,
    head: &[u8],
    tail: &[u8],
) -> Result<String, String> {
    let chunk_len = HASH_CHUNK_SIZE as usize;
    if file_size < HASH_CHUNK_SIZE {
        return Err(format!(
            "file too small for OpenSubtitles hash: {file_size} < {HASH_CHUNK_SIZE}"
        ));
    }
    if head.len() < chunk_len || tail.len() < chunk_len {
        return Err(format!(
            "hash chunks must be at least {HASH_CHUNK_SIZE} bytes"
        ));
    }

    let mut hash: u64 = file_size;
    for slice in [&head[..chunk_len], &tail[..chunk_len]] {
        for &bytes in slice.as_chunks::<8>().0 {
            hash = hash.wrapping_add(u64::from_le_bytes(bytes));
        }
    }
    Ok(format!("{hash:016x}"))
}

/// Computes the standard 64-bit OpenSubtitles hash asynchronously from any seekable reader.
pub async fn compute_opensubtitles_hash_async<R: AsyncRead + AsyncSeek + Unpin>(
    reader: &mut R,
    file_size: u64,
) -> Result<String, String> {
    if file_size < HASH_CHUNK_SIZE {
        return Err(format!(
            "file too small for OpenSubtitles hash: {file_size} < {HASH_CHUNK_SIZE}"
        ));
    }
    let chunk_len = HASH_CHUNK_SIZE as usize;
    let mut head = vec![0u8; chunk_len];
    let mut tail = vec![0u8; chunk_len];

    reader
        .seek(SeekFrom::Start(0))
        .await
        .map_err(|e| format!("failed to seek to video start: {e}"))?;
    reader
        .read_exact(&mut head)
        .await
        .map_err(|e| format!("failed to read video head chunk: {e}"))?;

    reader
        .seek(SeekFrom::Start(file_size - HASH_CHUNK_SIZE))
        .await
        .map_err(|e| format!("failed to seek to video tail: {e}"))?;
    reader
        .read_exact(&mut tail)
        .await
        .map_err(|e| format!("failed to read video tail chunk: {e}"))?;

    compute_opensubtitles_hash_from_chunks(file_size, &head, &tail)
}

/// Scores an OpenSubtitles candidate release quality (lower is better):
/// `0` = exact `videoHash` match (`m == "h"`), `1` = HD/BluRay/YIFY/WEB release,
/// `2` = neutral/unknown release, `3` = CAM/Telesync/DVDSCR/split-CD rip.
pub(crate) fn subtitle_release_rank(
    match_type: &str,
    format: &str,
    group: &str,
    release: &str,
    file_name: &str,
) -> u8 {
    if match_type.trim().eq_ignore_ascii_case("h") {
        return 0;
    }
    let combined = format!("{format} {group} {release} {file_name}").to_ascii_lowercase();
    if BAD_RELEASE_TOKENS.iter().any(|tok| combined.contains(tok)) {
        return 3;
    }
    if GOOD_RELEASE_TOKENS.iter().any(|tok| combined.contains(tok)) {
        return 1;
    }
    2
}
