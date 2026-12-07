use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use openvault_core::player::{
    MpvLaunchOptions, build_mpv_args, find_local_subtitles, load_mpv_stream,
    parse_mpv_number_reply, query_mpv_progress, seek_mpv_relative, set_mpv_paused,
    set_mpv_subtitle,
};
use openvault_core::storage::{SUBTITLES_DIR_NAME, SessionDir};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("openvault_player_{label}_{}_{nanos}", std::process::id()))
}

#[test]
fn test_build_mpv_args_hardens_title_subtitles_and_end_of_options() {
    let dir = unique_temp_dir("args");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let es = dir.join("movie.es.srt");
    let en = dir.join("movie.en.srt");
    std::fs::write(&es, b"1\n00:00:01,000 --> 00:00:02,000\nHola\n").expect("write es");
    std::fs::write(&en, b"1\n00:00:01,000 --> 00:00:02,000\nHello\n").expect("write en");

    let opts = MpvLaunchOptions {
        target: "--script=evil.lua".into(),
        title: "Blade Runner\n2049\r\0Injected".into(),
        start_secs: 120,
        subtitle_paths: vec![
            es.clone(),
            en.clone(),
            PathBuf::from("http://127.0.0.1:9999/evil.srt"),
        ],
        ipc_path: dir.join("mpv.sock"),
        auth_token: None,
    };

    let args = build_mpv_args(&opts);
    assert!(args.contains(&"--sub-auto=no".to_string()));
    assert!(args.contains(&"--force-media-title=Blade Runner2049Injected".to_string()));
    assert!(args.contains(&"--start=120".to_string()));
    assert_eq!(args.iter().filter(|a| a.starts_with("--sub-file=")).count(), 2);
    assert_eq!(args.get(args.len() - 2).map(String::as_str), Some("--"));
    assert_eq!(args.last().map(String::as_str), Some("--script=evil.lua"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn test_build_mpv_args_hides_stream_url_and_token_from_cmdline() {
    let opts = MpvLaunchOptions {
        target: "http://127.0.0.1:4242/stream".into(),
        title: "Dune".into(),
        start_secs: 5,
        subtitle_paths: vec![],
        ipc_path: PathBuf::from("/tmp/mpv-sec.sock"),
        auth_token: Some("super_secret_bearer_token_012345".into()),
    };

    let args = build_mpv_args(&opts);
    assert!(!args.iter().any(|a| a.starts_with("--start=")));
    assert!(args.contains(&"--idle=once".to_string()));
    assert!(!args.iter().any(|a| a.contains("super_secret_bearer_token")));
    assert!(!args.iter().any(|a| a.contains("127.0.0.1:4242")));
}

#[test]
fn test_parse_mpv_number_reply() {
    assert_eq!(parse_mpv_number_reply(r#"{"data":123.45,"error":"success"}"#), Some(123.45));
    assert_eq!(parse_mpv_number_reply(r#"{"data":0,"error":"success"}"#), Some(0.0));
    assert_eq!(parse_mpv_number_reply(r#"{"error":"property unavailable"}"#), None);
    assert_eq!(parse_mpv_number_reply(r#"{"data":"not-a-number","error":"success"}"#), None);
    assert_eq!(parse_mpv_number_reply("not json"), None);
}

#[test]
fn test_find_local_subtitles_isolates_ov_subs_and_rejects_symlinks() {
    let dir = unique_temp_dir("subs");
    let ov_subs = dir.join(SUBTITLES_DIR_NAME);
    std::fs::create_dir_all(&ov_subs).expect("create .ov-subs");

    let video = dir.join("film.mkv");
    // Untrusted .srt sitting alongside the torrent video MUST be ignored!
    let untrusted = dir.join("film.es.srt");
    std::fs::write(&video, b"video").expect("write video");
    std::fs::write(&untrusted, b"untrusted").expect("write untrusted");

    for name in ["film.en.srt", "film.fr.srt", "film.es-2.srt", "film.es-1.srt", "readme.txt"] {
        std::fs::write(ov_subs.join(name), b"trusted").expect("write trusted sub");
    }

    #[cfg(unix)]
    {
        let secret = dir.join("outside_secret.srt");
        std::fs::write(&secret, b"secret").expect("write secret");
        std::os::unix::fs::symlink(&secret, ov_subs.join("film.es-0.srt")).expect("symlink");
    }

    let found = find_local_subtitles(&video);
    let names: Vec<String> = found
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .collect();
    assert_eq!(
        names,
        vec!["film.es-1.srt", "film.es-2.srt", "film.en.srt", "film.fr.srt"]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[tokio::test]
async fn test_mpv_ipc_controls_and_progress_roundtrip() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::UnixListener;

    let session = SessionDir::new().expect("create 0o700 session dir");
    let sock_path = session.path().join("mpv-test.sock");
    let listener = UnixListener::bind(&sock_path).expect("bind mock mpv socket");

    let server_task = tokio::spawn(async move {
        let mut received = Vec::new();
        for _ in 0..6 {
            let (mut stream, _) = listener.accept().await.expect("accept ipc client");
            let (r, mut w) = stream.split();
            let mut reader = BufReader::new(r);
            let mut line = String::new();
            while reader.read_line(&mut line).await.expect("read cmd") > 0 {
                received.push(line.trim().to_string());
                let reply = if line.contains("time-pos") {
                    "{\"event\":\"property-change\"}\n{\"data\":42.9,\"error\":\"success\"}\n"
                } else if line.contains("duration") {
                    "{\"data\":120.2,\"error\":\"success\"}\n"
                } else {
                    "{\"error\":\"success\"}\n"
                };
                w.write_all(reply.as_bytes()).await.expect("write reply");
                line.clear();
            }
        }
        received
    });

    load_mpv_stream(&sock_path, "http://127.0.0.1:9000/stream", Some("tok123"))
        .await
        .expect("load_mpv_stream");
    set_mpv_paused(&sock_path, true).await.expect("set_mpv_paused");
    seek_mpv_relative(&sock_path, -10.0).await.expect("seek_mpv_relative");
    set_mpv_subtitle(&sock_path, Some(2)).await.expect("set_mpv_subtitle");
    let progress = query_mpv_progress(&sock_path).await;
    assert_eq!(progress, Some((42, 120)));

    let cmds = server_task.await.expect("join mock server");
    assert!(cmds.iter().any(|c| c.contains("Authorization: Bearer tok123")));
    assert!(cmds.iter().any(|c| c.contains("loadfile")));
    assert!(cmds.iter().any(|c| c.contains("\"pause\",true")));
    assert!(cmds.iter().any(|c| c.contains("\"seek\",-10.0,\"relative\"")));
    assert!(cmds.iter().any(|c| c.contains("\"sid\",2")));
}
