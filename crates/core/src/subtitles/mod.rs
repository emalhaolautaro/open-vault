pub mod batch;
pub mod decode;
pub mod hash;
pub mod opensubtitles;
mod opensubtitles_parse;
pub mod yify;
mod yify_parse;

pub use batch::{
    MAX_SUBTITLE_LANGUAGES, download_all_for_movie, download_stream_subtitles,
    list_subtitles_for_imdb,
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
