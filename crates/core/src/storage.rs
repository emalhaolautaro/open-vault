use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const APP_DIR_NAME: &str = "open-vault";
pub const SESSION_PREFIX: &str = "open-vault-session-";
pub const SUBTITLES_DIR_NAME: &str = ".ov-subs";

pub fn app_config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(APP_DIR_NAME))
}

pub fn app_cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join(APP_DIR_NAME))
}

pub fn ephemeral_streams_dir() -> Option<PathBuf> {
    app_cache_dir().map(|dir| dir.join("streams"))
}

pub fn vhs_cache_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join(APP_DIR_NAME).join("vhs-cache"))
}

/// Removes leftover ephemeral stream directories from previous runs without following symlinks.
pub fn cleanup_ephemeral_streams() {
    let Some(base) = ephemeral_streams_dir() else { return };
    let Ok(meta) = fs::symlink_metadata(&base) else { return };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(&base) else { return };
    for entry in entries.flatten() {
        if let Ok(ft) = entry.file_type()
            && ft.is_dir()
            && !ft.is_symlink()
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(unix)]
fn set_mode(builder: &mut tempfile::Builder<'_, '_>, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    builder.permissions(fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn set_mode(_builder: &mut tempfile::Builder<'_, '_>, _mode: u32) {}

/// Atomically writes `bytes` to `path` via a same-directory `NamedTempFile` + `persist`.
pub fn atomic_write(path: &Path, bytes: &[u8], restrict_owner_only: bool) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("failed to create parent directory: {e}"))?;

    let mut builder = tempfile::Builder::new();
    builder.prefix(".ov-tmp-");
    set_mode(&mut builder, if restrict_owner_only { 0o600 } else { 0o644 });

    let mut tmp = builder
        .tempfile_in(parent)
        .map_err(|e| format!("failed to create temporary file: {e}"))?;

    #[cfg(unix)]
    if restrict_owner_only {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("failed to restrict temporary file permissions: {e}"))?;
    }

    tmp.write_all(bytes).map_err(|e| format!("failed to write temporary file: {e}"))?;
    tmp.as_file().sync_all().map_err(|e| format!("failed to sync temporary file: {e}"))?;
    tmp.persist(path).map_err(|e| format!("failed to persist file atomically: {e}"))?;
    Ok(())
}

#[derive(Debug)]
enum SessionBacking {
    Temp(tempfile::TempDir),
    Custom(PathBuf),
}

#[derive(Debug)]
pub struct SessionDir {
    backing: SessionBacking,
}

impl SessionDir {
    pub fn new() -> Result<Self, String> {
        let base = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
        fs::create_dir_all(&base).map_err(|e| format!("failed to prepare runtime dir: {e}"))?;
        let mut builder = tempfile::Builder::new();
        builder.prefix(SESSION_PREFIX);
        set_mode(&mut builder, 0o700);
        let dir = builder
            .tempdir_in(&base)
            .map_err(|e| format!("failed to create session dir: {e}"))?;
        Ok(Self { backing: SessionBacking::Temp(dir) })
    }

    pub fn new_at(path: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&path).map_err(|e| format!("failed to create session dir: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .map_err(|e| format!("failed to set session dir permissions: {e}"))?;
        }
        Ok(Self { backing: SessionBacking::Custom(path) })
    }

    pub fn path(&self) -> &Path {
        match &self.backing {
            SessionBacking::Temp(dir) => dir.path(),
            SessionBacking::Custom(path) => path.as_path(),
        }
    }
}

impl Drop for SessionDir {
    fn drop(&mut self) {
        if let SessionBacking::Custom(path) = &self.backing {
            let _ = fs::remove_dir_all(path);
        }
    }
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    fn delete(&self, key: &str) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct FileSecretStore {
    path: PathBuf,
}

impl FileSecretStore {
    pub fn default_store() -> Option<Self> {
        app_config_dir().map(|dir| Self::new_at(dir.join("secrets.json")))
    }

    pub fn new_at(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_map(&self) -> BTreeMap<String, String> {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    fn write_map(&self, map: &BTreeMap<String, String>) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(map).map_err(|e| e.to_string())?;
        atomic_write(&self.path, &json, true)
    }
}

impl SecretStore for FileSecretStore {
    fn get(&self, key: &str) -> Option<String> {
        self.read_map().remove(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        let mut map = self.read_map();
        map.insert(key.to_string(), value.to_string());
        self.write_map(&map)
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        let mut map = self.read_map();
        if map.remove(key).is_some() {
            self.write_map(&map)?;
        }
        Ok(())
    }
}
