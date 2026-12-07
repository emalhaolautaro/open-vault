use std::io::SeekFrom;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};

pub const HASH_CHUNK_SIZE: u64 = 65_536;

const BAD_RELEASE_TOKENS: &[&str] = &[
    "telesync", "hdcam", "dvdscr", "scr.", ".ts.", " ts ", "ts.srt", "cam.", ".cam", "camrip",
    "cd1", "cd2", "prologue",
];

const GOOD_RELEASE_TOKENS: &[&str] = &[
    "yify", "yts", "bluray", "blu-ray", "brrip", "bdrip", "web-dl", "webrip", "1080p", "720p",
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
        return Err(format!("file too small for OpenSubtitles hash: {file_size} < {HASH_CHUNK_SIZE}"));
    }
    if head.len() < chunk_len || tail.len() < chunk_len {
        return Err(format!("hash chunks must be at least {HASH_CHUNK_SIZE} bytes"));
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
        return Err(format!("file too small for OpenSubtitles hash: {file_size} < {HASH_CHUNK_SIZE}"));
    }
    let chunk_len = HASH_CHUNK_SIZE as usize;
    let (mut head, mut tail) = (vec![0u8; chunk_len], vec![0u8; chunk_len]);

    reader.seek(SeekFrom::Start(0)).await.map_err(|e| format!("failed to seek to video start: {e}"))?;
    reader.read_exact(&mut head).await.map_err(|e| format!("failed to read video head chunk: {e}"))?;
    reader.seek(SeekFrom::Start(file_size - HASH_CHUNK_SIZE)).await.map_err(|e| format!("failed to seek to video tail: {e}"))?;
    reader.read_exact(&mut tail).await.map_err(|e| format!("failed to read video tail chunk: {e}"))?;

    compute_opensubtitles_hash_from_chunks(file_size, &head, &tail)
}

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

/// Scores a subtitle release description against `movie_format` for format/resolution matching.
pub(crate) fn score_release_format(row_text: &str, movie_format: Option<&str>) -> i32 {
    let Some(fmt) = movie_format.map(str::trim).filter(|s| !s.is_empty()) else { return 0 };
    let (row_low, fmt_low) = (row_text.to_ascii_lowercase(), fmt.to_ascii_lowercase());
    let has_tok = |s: &str, tok: &str| s.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == tok);
    let src = |s: &str| {
        if ["bluray", "blu-ray", "brrip", "bdrip"].iter().any(|k| s.contains(k)) { Some(1u8) }
        else if s.contains("web-dl") || s.contains("webrip") || has_tok(s, "web") { Some(2) }
        else if s.contains("dvdrip") { Some(3) }
        else { None }
    };
    let res = |s: &str| {
        if s.contains("2160p") || has_tok(s, "4k") { Some(2160u16) }
        else if s.contains("1080p") { Some(1080) }
        else if s.contains("720p") { Some(720) }
        else { None }
    };
    let bad = |s: &str| {
        BAD_RELEASE_TOKENS.iter().any(|k| s.contains(k)) || ["cam", "cd1", "cd2"].iter().any(|t| has_tok(s, t))
    };

    let mut score = 0i32;
    if src(&fmt_low).is_some() && src(&fmt_low) == src(&row_low) { score += 4; }
    if res(&fmt_low).is_some() && res(&fmt_low) == res(&row_low) { score += 3; }
    if row_low.contains("yify") || row_low.contains("yts") { score += 2; }
    if bad(&row_low) && !bad(&fmt_low) { score -= 10; }
    score
}
