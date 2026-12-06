mod download_store;
pub mod downloads;
pub mod engine;
pub mod magnet;
mod range;
pub mod security;
pub mod server;
pub mod stream;

pub use downloads::DownloadManager;
pub use engine::{
    ActiveTorrent, TorrentEngine, TorrentStatsSnapshot, select_largest_video_file,
};
pub use magnet::build_magnet;
pub use security::{
    ALLOWED_VIDEO_EXTS, is_allowed_video_file, safe_delete_download_dir, sanitize_movie_id,
    validate_info_hash,
};
pub use server::{LocalStreamServer, RangeError, parse_byte_range};
pub use stream::{EphemeralStream, start_ephemeral_stream};
