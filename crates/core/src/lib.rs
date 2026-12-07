#![forbid(unsafe_code)]

pub mod cache;
pub mod config;
#[cfg(any(test, feature = "mock"))]
pub mod mock;
pub mod models;
pub mod player;
pub mod ports;
pub mod providers;
pub mod services;
pub mod storage;
pub mod store;
pub mod subtitles;
pub mod torrent;

pub use reqwest::Client as HttpClient;
