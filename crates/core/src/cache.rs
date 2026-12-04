use image::imageops::FilterType;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_CACHE_CAPACITY: usize = 50;

pub struct ImageCache {
    ephemeral_dir: PathBuf,
    vhs_dir: PathBuf,
    max_entries: usize,
    entries: HashMap<String, Vec<u8>>,
    order: VecDeque<String>,
}

impl ImageCache {
    pub fn new(ephemeral_dir: PathBuf, vhs_dir: PathBuf, max_entries: usize) -> Self {
        Self {
            ephemeral_dir,
            vhs_dir,
            max_entries: max_entries.max(1),
            entries: HashMap::new(),
            order: VecDeque::new(),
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
        self.entries.contains_key(key)
    }

    pub fn get(&mut self, key: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.entries.get(key).cloned() {
            self.touch_key(key);
            return Some(bytes);
        }
        let safe = sanitize_key(key);
        let disk_bytes = read_disk_entry(&self.vhs_dir, &safe)
            .or_else(|| read_disk_entry(&self.ephemeral_dir, &safe))?;
        self.insert_memory(key.to_string(), disk_bytes.clone());
        Some(disk_bytes)
    }

    pub fn insert_ephemeral(&mut self, key: &str, bytes: Vec<u8>) {
        write_disk_entry(&self.ephemeral_dir, &sanitize_key(key), &bytes);
        self.insert_memory(key.to_string(), bytes);
    }

    pub fn insert_vhs(&mut self, movie_id: &str, kind: &str, bytes: Vec<u8>) {
        let key = vhs_asset_key(movie_id, kind);
        write_disk_entry(&self.vhs_dir, &key, &bytes);
        self.insert_memory(key, bytes);
    }

    pub fn remove_vhs_movie(&mut self, movie_id: &str) {
        let prefix = format!("{}_", sanitize_key(movie_id));
        self.entries.retain(|k, _| !k.starts_with(&prefix));
        self.order.retain(|k| !k.starts_with(&prefix));
        remove_vhs_files(&self.vhs_dir, movie_id);
    }

    fn insert_memory(&mut self, key: String, bytes: Vec<u8>) {
        if self.entries.contains_key(&key) {
            self.entries.insert(key.clone(), bytes);
            self.touch_key(&key);
            return;
        }
        while self.entries.len() >= self.max_entries {
            let Some(oldest) = self.order.pop_front() else { break };
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, bytes);
    }

    fn touch_key(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }
}

pub fn vhs_asset_key(movie_id: &str, kind: &str) -> String {
    format!("{}_{}", sanitize_key(movie_id), sanitize_key(kind))
}

pub fn remove_vhs_files(vhs_dir: &Path, movie_id: &str) {
    let prefix = format!("{}_", sanitize_key(movie_id));
    let exact = format!("{}.img", sanitize_key(movie_id));
    let Ok(entries) = fs::read_dir(vhs_dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && (s.starts_with(&prefix) || s == exact)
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

fn sanitize_key(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn read_disk_entry(dir: &Path, safe_key: &str) -> Option<Vec<u8>> {
    fs::read(dir.join(format!("{safe_key}.img"))).ok()
}

fn write_disk_entry(dir: &Path, safe_key: &str, bytes: &[u8]) {
    if fs::create_dir_all(dir).is_ok() {
        let _ = fs::write(dir.join(format!("{safe_key}.img")), bytes);
    }
}
