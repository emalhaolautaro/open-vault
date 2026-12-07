use std::fs;
use std::io::Cursor;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use bytes::Bytes;
use image::ImageFormat;
use image::imageops::FilterType;
use lru::LruCache;

pub const DEFAULT_CACHE_CAPACITY: usize = 50;
const VHS_MAX_WIDTH: u32 = 300;
const VHS_MAX_HEIGHT: u32 = 450;

pub struct ImageCache {
    vhs_dir: PathBuf,
    max_entries: usize,
    entries: LruCache<String, Bytes>,
}

impl ImageCache {
    pub fn new(_ephemeral_dir: PathBuf, vhs_dir: PathBuf, max_entries: usize) -> Self {
        Self::with_vhs_dir(vhs_dir, max_entries)
    }

    pub fn with_vhs_dir(vhs_dir: PathBuf, max_entries: usize) -> Self {
        let cap = NonZeroUsize::new(max_entries.max(1)).unwrap_or(NonZeroUsize::MIN);
        Self {
            vhs_dir,
            max_entries: cap.get(),
            entries: LruCache::new(cap),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn contains_in_memory(&self, key: &str) -> bool {
        self.entries.contains(key)
    }

    pub fn peek(&self, key: &str) -> Option<&Bytes> {
        self.entries.peek(key)
    }

    pub fn get(&mut self, key: &str) -> Option<Bytes> {
        if let Some(bytes) = self.entries.get(key).cloned() {
            return Some(bytes);
        }
        let safe = sanitize_key(key);
        let disk_bytes = read_vhs_entry(&self.vhs_dir, &safe)?;
        self.entries.put(key.to_string(), disk_bytes.clone());
        Some(disk_bytes)
    }

    pub fn insert_ephemeral(&mut self, key: &str, bytes: impl Into<Bytes>) {
        self.entries.put(key.to_string(), bytes.into());
    }

    pub fn insert_vhs(&mut self, movie_id: &str, kind: &str, bytes: impl Into<Bytes>) -> Bytes {
        let key = vhs_asset_key(movie_id, kind);
        let raw = bytes.into();
        let stored = encode_vhs_webp(&raw)
            .map(Bytes::from)
            .unwrap_or(raw);
        write_vhs_entry(&self.vhs_dir, &key, &stored);
        self.entries.put(key, stored.clone());
        stored
    }

    pub fn remove_vhs_movie(&mut self, movie_id: &str) {
        let prefix = format!("{}_", sanitize_key(movie_id));
        let keys: Vec<String> = self
            .entries
            .iter()
            .filter(|&(k, _)| k.starts_with(&prefix))
            .map(|(k, _)| k.clone())
            .collect();
        for key in keys {
            self.entries.pop(&key);
        }
        remove_vhs_files(&self.vhs_dir, movie_id);
    }
}

pub fn vhs_asset_key(movie_id: &str, kind: &str) -> String {
    format!("{}_{}", sanitize_key(movie_id), sanitize_key(kind))
}

pub fn remove_vhs_files(vhs_dir: &Path, movie_id: &str) {
    let prefix = format!("{}_", sanitize_key(movie_id));
    let legacy = format!("{}.img", sanitize_key(movie_id));
    let Ok(entries) = fs::read_dir(vhs_dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && (s.starts_with(&prefix) || s == legacy)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn extract_palette(bytes: &[u8]) -> Option<([u8; 3], [u8; 3])> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgb = img.resize(32, 32, FilterType::Nearest).to_rgb8();
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    let (mut best_accent, mut best_score) = ([220u8, 170, 90], 0u32);

    for pixel in rgb.pixels() {
        let [r, g, b] = pixel.0;
        sum = [sum[0] + u64::from(r), sum[1] + u64::from(g), sum[2] + u64::from(b)];
        count += 1;
        let sat = u32::from(r.max(g).max(b) - r.min(g).min(b));
        let lum = (u32::from(r) + u32::from(g) + u32::from(b)) / 3;
        let score = if (40..=230).contains(&lum) { sat * 2 + lum / 4 } else { sat };
        if score > best_score {
            best_score = score;
            best_accent = [r, g, b];
        }
    }
    if count == 0 {
        return None;
    }
    let primary = [(sum[0] / count) as u8, (sum[1] / count) as u8, (sum[2] / count) as u8];
    Some((primary, if best_score > 16 { best_accent } else { primary }))
}

fn encode_vhs_webp(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img.resize(VHS_MAX_WIDTH, VHS_MAX_HEIGHT, FilterType::Triangle);
    let mut out = Cursor::new(Vec::new());
    resized.write_to(&mut out, ImageFormat::WebP).ok()?;
    Some(out.into_inner())
}

fn sanitize_key(raw: &str) -> String {
    raw.chars()
        .take(120)
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn read_vhs_entry(dir: &Path, safe_key: &str) -> Option<Bytes> {
    fs::read(dir.join(format!("{safe_key}.webp")))
        .or_else(|_| fs::read(dir.join(format!("{safe_key}.img"))))
        .ok()
        .map(Bytes::from)
}

fn write_vhs_entry(dir: &Path, safe_key: &str, bytes: &[u8]) {
    if fs::create_dir_all(dir).is_ok() {
        let _ = crate::storage::atomic_write(&dir.join(format!("{safe_key}.webp")), bytes, false);
    }
}
