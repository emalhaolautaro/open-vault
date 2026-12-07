pub mod batch;
pub mod decode;
pub mod hash;
pub mod opensubtitles;
mod opensubtitles_parse;
pub mod yify;
mod yify_parse;

use isolang::Language;

pub use batch::{
    MAX_SUBTITLE_LANGUAGES, SUBTITLES_SUBDIR, download_all_for_movie,
    download_all_for_movie_with_client, download_stream_subtitles,
    download_stream_subtitles_with_client, is_opensubtitles_url, list_subtitles_for_imdb,
    list_subtitles_for_imdb_with_client, resolve_subtitles_dir,
};
pub use decode::{decode_srt_bytes, extract_srt_from_zip};
pub use hash::{
    HASH_CHUNK_SIZE, compute_opensubtitles_hash_async, compute_opensubtitles_hash_from_chunks,
};
pub use opensubtitles::{
    DEFAULT_OPENSUBTITLES_URL, OpenSubtitlesClient, OpenSubtitlesQuery, parse_opensubtitles_json,
    parse_opensubtitles_json_variants, validate_stremio_sub_url,
};
pub use yify::{
    SubtitleEntry, YifySubtitleClient, parse_yify_html, parse_yify_html_for_format,
    validate_download_url,
};

fn normalize_iso_alias(token: &str) -> &str {
    match token {
        "fre" => "fra",
        "ger" => "deu",
        "chi" | "zht" | "zhs" | "ze" | "zt" => "zho",
        "dut" => "nld",
        "cze" => "ces",
        "gre" | "greek" => "ell",
        "rum" => "ron",
        "alb" => "sqi",
        "arm" => "hye",
        "baq" => "eus",
        "bur" => "mya",
        "geo" => "kat",
        "ice" => "isl",
        "mac" => "mkd",
        "mao" => "mri",
        "may" => "msa",
        "per" | "farsi" => "fas",
        "slo" => "slk",
        "tib" => "bod",
        "wel" => "cym",
        "pob" | "pb" => "por",
        "spl" | "spn" => "spa",
        other => other,
    }
}

fn lookup_single_token(token: &str) -> Option<Language> {
    let norm = normalize_iso_alias(token);
    Language::from_639_1(norm)
        .or_else(|| Language::from_639_3(norm))
        .or_else(|| Language::from_name_lowercase(norm))
}

/// Resolves ISO 639-1, ISO 639-2/B, ISO 639-3, or English language names via `isolang`.
pub(crate) fn resolve_language(raw: &str) -> Option<Language> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if let Some(lang) = lookup_single_token(&lower) {
        return Some(lang);
    }
    lower
        .split(['(', ')', '/', '-', '_', ' '])
        .filter(|s| !s.is_empty())
        .filter_map(lookup_single_token)
        .find(|l| l.to_639_1().is_some())
}
