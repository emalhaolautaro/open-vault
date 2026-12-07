use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::player::ipc::spawn_ipc_stream_bootstrap;
use crate::storage::SUBTITLES_DIR_NAME;

#[derive(Debug, Clone)]
pub struct MpvLaunchOptions {
    pub target: String,
    pub title: String,
    pub start_secs: u64,
    pub subtitle_paths: Vec<PathBuf>,
    pub ipc_path: PathBuf,
    pub auth_token: Option<String>,
}

fn sanitize_mpv_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| !matches!(c, '\0' | '\r' | '\n'))
        .collect()
}

/// Builds hardened CLI arguments for launching `mpv` with JSON IPC enabled.
/// When `auth_token` is present on Unix, neither the stream URL nor the token is placed on the CLI;
/// instead `--idle=once` is used and `MpvSession::launch` feeds them over the `0o700` IPC socket.
pub fn build_mpv_args(opts: &MpvLaunchOptions) -> Vec<String> {
    let clean_title = sanitize_mpv_title(&opts.title);
    let mut args = vec![
        "--hwdec=auto-safe".to_string(),
        "--save-position-on-quit=no".to_string(),
        "--sub-auto=no".to_string(),
        format!("--force-media-title={clean_title}"),
        format!("--input-ipc-server={}", opts.ipc_path.display()),
    ];
    if opts.start_secs > 5 {
        args.push(format!("--start={}", opts.start_secs));
    }
    for sub in &opts.subtitle_paths {
        if let Ok(meta) = std::fs::symlink_metadata(sub)
            && !meta.file_type().is_symlink()
            && meta.is_file()
            && let Ok(canon) = std::fs::canonicalize(sub)
        {
            args.push(format!("--sub-file={}", canon.display()));
        }
    }

    if cfg!(unix) && opts.auth_token.is_some() {
        args.push("--idle=once".to_string());
        args.push("--force-window=immediate".to_string());
    } else {
        if let Some(tok) = opts.auth_token.as_deref() {
            let clean_tok: String = tok.chars().filter(|c| !matches!(c, '\0' | '\r' | '\n')).collect();
            args.push(format!("--http-header-fields=Authorization: Bearer {clean_tok}"));
        }
        args.push("--".to_string());
        args.push(opts.target.clone());
    }
    args
}

pub struct MpvSession {
    child: Child,
    ipc_path: PathBuf,
}

impl MpvSession {
    pub fn launch(opts: &MpvLaunchOptions) -> Result<Self, String> {
        if let Some(parent) = opts.ipc_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create mpv IPC parent dir: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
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

        if cfg!(unix)
            && let Some(token) = opts.auth_token.clone()
        {
            spawn_ipc_stream_bootstrap(opts.ipc_path.clone(), opts.target.clone(), token);
        }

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

/// Scans ONLY the app-owned `.ov-subs` directory associated with `video_path` for regular `.srt`
/// files (never following symlinks), ordering Spanish tracks first.
pub fn find_local_subtitles(video_path: &Path) -> Vec<PathBuf> {
    let Some(parent) = video_path.parent() else {
        return Vec::new();
    };
    let in_subs_tree = parent
        .ancestors()
        .any(|a| a.file_name().and_then(|n| n.to_str()) == Some(SUBTITLES_DIR_NAME));
    let subs_dir = if in_subs_tree {
        parent.to_path_buf()
    } else {
        parent.join(SUBTITLES_DIR_NAME)
    };

    let Ok(dir_meta) = std::fs::symlink_metadata(&subs_dir) else {
        return Vec::new();
    };
    if dir_meta.file_type().is_symlink() || !dir_meta.is_dir() {
        return Vec::new();
    }

    let Ok(entries) = std::fs::read_dir(&subs_dir) else {
        return Vec::new();
    };

    let mut subs: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let ft = entry.file_type().ok()?;
            if ft.is_symlink() || !ft.is_file() {
                return None;
            }
            let path = entry.path();
            let is_srt = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("srt"));
            is_srt.then(|| std::fs::canonicalize(&path).ok())?
        })
        .collect();

    subs.sort_by_key(|p| subtitle_sort_key(p));
    subs
}
