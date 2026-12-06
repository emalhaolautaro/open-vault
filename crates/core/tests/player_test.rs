use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use openvault_core::player::ipc::parse_mpv_number_reply;
use openvault_core::player::{MpvLaunchOptions, build_mpv_args, find_local_subtitles};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "openvault_player_{label}_{}_{nanos}",
        std::process::id()
    ))
}

#[test]
fn test_build_mpv_args_with_resume_and_subtitles() {
    let opts = MpvLaunchOptions {
        target: "http://127.0.0.1:4242/tok/stream".into(),
        title: "Blade Runner 2049".into(),
        start_secs: 120,
        subtitle_paths: vec![
            PathBuf::from("/tmp/movie.es.srt"),
            PathBuf::from("/tmp/movie.en.srt"),
        ],
        ipc_path: PathBuf::from("/tmp/mpv.sock"),
    };

    let args = build_mpv_args(&opts);
    assert_eq!(
        args,
        vec![
            "--hwdec=auto-safe",
            "--save-position-on-quit=no",
            "--force-media-title=Blade Runner 2049",
            "--input-ipc-server=/tmp/mpv.sock",
            "--start=120",
            "--sub-file=/tmp/movie.es.srt",
            "--sub-file=/tmp/movie.en.srt",
            "http://127.0.0.1:4242/tok/stream",
        ]
    );
}

#[test]
fn test_build_mpv_args_omits_short_start_secs() {
    let opts = MpvLaunchOptions {
        target: "/movies/clip.mkv".into(),
        title: "Clip".into(),
        start_secs: 5,
        subtitle_paths: vec![],
        ipc_path: PathBuf::from("/tmp/mpv2.sock"),
    };

    let args = build_mpv_args(&opts);
    assert!(!args.iter().any(|a| a.starts_with("--start=")));
    assert_eq!(args.last().map(String::as_str), Some("/movies/clip.mkv"));
}

#[test]
fn test_parse_mpv_number_reply() {
    assert_eq!(
        parse_mpv_number_reply(r#"{"data":123.45,"error":"success"}"#),
        Some(123.45)
    );
    assert_eq!(
        parse_mpv_number_reply(r#"{"data":0,"error":"success"}"#),
        Some(0.0)
    );
    assert_eq!(
        parse_mpv_number_reply(r#"{"error":"property unavailable"}"#),
        None
    );
    assert_eq!(
        parse_mpv_number_reply(r#"{"data":"not-a-number","error":"success"}"#),
        None
    );
    assert_eq!(parse_mpv_number_reply("not json"), None);
}

#[test]
fn test_find_local_subtitles_spanish_first() {
    let dir = unique_temp_dir("subs");
    assert!(std::fs::create_dir_all(&dir).is_ok());

    let video = dir.join("film.mkv");
    let en = dir.join("film.en.srt");
    let fr = dir.join("film.fr.srt");
    let es = dir.join("film.es.srt");
    let txt = dir.join("readme.txt");

    for path in [&video, &en, &fr, &es, &txt] {
        assert!(std::fs::write(path, b"placeholder").is_ok());
    }

    let found = find_local_subtitles(&video);
    let names: Vec<String> = found
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();
    assert_eq!(names, vec!["film.es.srt", "film.en.srt", "film.fr.srt"]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_find_local_subtitles_stream_spanish_variants_before_english() {
    let dir = unique_temp_dir("stream_subs");
    assert!(std::fs::create_dir_all(&dir).is_ok());

    let video = dir.join("stream.mkv");
    for name in [
        "stream.en-1.srt",
        "stream.es-3.srt",
        "stream.es-1.srt",
        "stream.es-2.srt",
    ] {
        assert!(std::fs::write(dir.join(name), b"placeholder").is_ok());
    }

    let found = find_local_subtitles(&video);
    let names: Vec<String> = found
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();
    assert_eq!(
        names,
        vec![
            "stream.es-1.srt",
            "stream.es-2.srt",
            "stream.es-3.srt",
            "stream.en-1.srt",
        ]
    );

    let _ = std::fs::remove_dir_all(&dir);
}
