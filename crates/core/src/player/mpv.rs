use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone)]
pub struct MpvLaunchOptions {
    pub target: String,
    pub title: String,
    pub start_secs: u64,
    pub subtitle_paths: Vec<PathBuf>,
    pub ipc_path: PathBuf,
}

/// Builds deterministic CLI arguments for launching `mpv` with JSON IPC enabled.
pub fn build_mpv_args(opts: &MpvLaunchOptions) -> Vec<String> {
    let mut args = vec![
        "--hwdec=auto-safe".to_string(),
        "--save-position-on-quit=no".to_string(),
        format!("--force-media-title={}", opts.title),
        format!("--input-ipc-server={}", opts.ipc_path.display()),
    ];
    if opts.start_secs > 5 {
        args.push(format!("--start={}", opts.start_secs));
    }
    for sub in &opts.subtitle_paths {
        args.push(format!("--sub-file={}", sub.display()));
    }
    args.push(opts.target.clone());
    args
}

pub struct MpvSession {
    child: Child,
    ipc_path: PathBuf,
}

impl MpvSession {
    pub fn launch(opts: &MpvLaunchOptions) -> Result<Self, String> {
        if let Some(parent) = opts.ipc_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::remove_file(&opts.ipc_path);

        let args = build_mpv_args(opts);
        let child = Command::new("mpv")
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "mpv is not installed or not found in PATH".to_string()
                } else {
                    format!("Failed to launch mpv: {e}")
                }
            })?;

        Ok(Self {
            child,
            ipc_path: opts.ipc_path.clone(),
        })
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn ipc_path(&self) -> &Path {
        &self.ipc_path
    }

    pub fn terminate(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.ipc_path);
    }
}

fn subtitle_sort_key(path: &Path) -> (u8, String) {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let rank = if name.ends_with(".es.srt")
        || (name.contains(".es-") && name.ends_with(".srt"))
        || name.ends_with(".spa.srt")
        || name.contains("spanish")
        || name.contains("espanol")
    {
        0
    } else {
        1
    };
    (rank, name)
}

/// Scans the parent directory of `video_path` for `.srt` files, ordering Spanish tracks first.
pub fn find_local_subtitles(video_path: &Path) -> Vec<PathBuf> {
    let Some(parent) = video_path.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };

    let mut subs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("srt"))
        })
        .collect();

    subs.sort_by_key(|p| subtitle_sort_key(p));
    subs
}
