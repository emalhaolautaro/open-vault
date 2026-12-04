use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub catalog_api_url: String,
    pub subtitles_api_url: String,
    pub tmdb_api_key: String,
    pub preferred_subtitle_lang: String,
    pub default_quality: String,
    pub downloads_dir: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        let downloads_dir = dirs::video_dir()
            .or_else(dirs::download_dir)
            .map(|p| p.join("OpenVault-Downloads").to_string_lossy().into_owned())
            .unwrap_or_else(|| "./downloads".to_string());

        Self {
            catalog_api_url: "https://yts.mx/api/v2".to_string(),
            subtitles_api_url: "https://yifysubtitles.ch".to_string(),
            tmdb_api_key: String::new(),
            preferred_subtitle_lang: "Español (Latino)".to_string(),
            default_quality: "1080p".to_string(),
            downloads_dir,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("open-vault").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };

        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path().ok_or_else(|| "No config directory found".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }
}
