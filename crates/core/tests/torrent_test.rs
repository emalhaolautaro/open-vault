use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use openvault_core::models::{DownloadState, Movie, TorrentSource};
use openvault_core::providers::{
    build_http_client, extract_host, fetch_image_bytes, is_public_ip, validate_https_public_url,
    validate_imdb_code, validate_tmdb_id,
};
use openvault_core::torrent::security::is_safe_relative_torrent_path;
use openvault_core::torrent::{
    DownloadManager, LocalStreamServer, RangeError, build_magnet, is_allowed_video_file,
    parse_byte_range, safe_delete_download_dir, sanitize_movie_id, select_largest_video_file,
    validate_info_hash,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn unique_temp_dir(label: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("openvault_torrent_{label}_{}_{nanos}", std::process::id()))
}

#[test]
fn test_validate_info_hash_and_safe_paths() {
    let v1 = "A1B2C3D4E5F60718293A4B5C6D7E8F9012345678";
    assert_eq!(validate_info_hash(v1), Ok(v1.to_ascii_lowercase()));

    let v2 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(validate_info_hash(v2), Ok(v2.to_string()));
    assert!(validate_info_hash("short").is_err());
    assert!(validate_info_hash(&format!("{v1}&tr=http://evil")).is_err());

    for ok in ["movie.mp4", "CLIP.MKV", "dir/sub.webm", "a.avi", "b.MOV"] {
        assert!(is_allowed_video_file(ok), "expected allowed: {ok}");
    }
    for bad in ["payload.exe", "run.sh", "script.bat", "evil.lnk", "noext"] {
        assert!(!is_allowed_video_file(bad), "expected blocked: {bad}");
    }

    assert!(is_safe_relative_torrent_path(std::path::Path::new("Sub/Movie.mkv")));
    assert!(!is_safe_relative_torrent_path(std::path::Path::new("../escape.mkv")));
    assert!(!is_safe_relative_torrent_path(std::path::Path::new("/abs/movie.mkv")));
    assert!(!is_safe_relative_torrent_path(std::path::Path::new(".ov-subs/evil.mkv")));
}

#[test]
fn test_sanitize_and_safe_delete_download_dir() {
    assert_eq!(sanitize_movie_id("tt12345_720p-1"), Ok("tt12345_720p-1".into()));
    assert!(sanitize_movie_id("").is_err());
    assert!(sanitize_movie_id("../escape").is_err());
    assert!(sanitize_movie_id("a/b").is_err());
    assert!(sanitize_movie_id("a\\b").is_err());
    assert!(sanitize_movie_id(&"a".repeat(65)).is_err());

    let root = unique_temp_dir("safe_del");
    let valid_sub = root.join("movie_42");
    std::fs::create_dir_all(&valid_sub).expect("create valid_sub");
    std::fs::write(valid_sub.join("video.mp4"), b"data").expect("write video");

    assert!(safe_delete_download_dir(&root, "..").is_err());
    assert!(safe_delete_download_dir(&root, "../other").is_err());
    assert!(safe_delete_download_dir(&root, "movie_42").is_ok());
    assert!(!valid_sub.exists());
    assert!(root.exists());

    #[cfg(unix)]
    {
        let outside = unique_temp_dir("outside_target");
        std::fs::create_dir_all(&outside).expect("create outside");
        std::os::unix::fs::symlink(&outside, root.join("sym_movie")).expect("create symlink");
        assert!(safe_delete_download_dir(&root, "sym_movie").is_err());
        assert!(outside.exists());
        let _ = std::fs::remove_dir_all(&outside);
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_build_magnet_and_select_largest_video_file() {
    let v1 = "0123456789abcdef0123456789abcdef01234567";
    let uri = build_magnet(v1, "Big Buck Bunny").expect("expected valid magnet");
    assert!(uri.starts_with(&format!("magnet:?xt=urn:btih:{v1}")));
    assert!(build_magnet("bad", "Title").is_err());

    let files = [
        (0, "setup.exe", 9_000_000_000),
        (1, ".ov-subs/poison.mkv", 9_500_000_000),
        (2, "../escape.mkv", 9_900_000_000),
        (3, "sample.mp4", 50_000_000),
        (4, "feature.mkv", 2_500_000_000),
    ];
    assert_eq!(select_largest_video_file(&files), Some(4));
    assert_eq!(select_largest_video_file(&[(0, "evil.exe", 100)]), None);
}

#[test]
fn test_parse_byte_range() {
    assert_eq!(parse_byte_range("bytes=0-1023", 4096), Ok((0, 1023)));
    assert_eq!(parse_byte_range("bytes=500-", 1000), Ok((500, 999)));
    assert_eq!(parse_byte_range("bytes=-200", 1000), Ok((800, 999)));
    assert_eq!(parse_byte_range("bytes=1000-1500", 1000), Err(RangeError::Unsatisfiable));
    assert_eq!(parse_byte_range("items=0-10", 1000), Err(RangeError::InvalidSyntax));
}

async fn send_raw_http(addr: &str, req: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    stream.write_all(req.as_bytes()).await.expect("write");
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).await.expect("read");
    String::from_utf8_lossy(&resp).into_owned()
}

#[tokio::test]
async fn test_local_stream_server_range_and_bearer_auth() {
    let dir = unique_temp_dir("stream_srv");
    std::fs::create_dir_all(&dir).expect("create dir");
    let file_path = dir.join("clip.mp4");
    std::fs::write(&file_path, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ").expect("write clip");

    let server = LocalStreamServer::serve_file(file_path).await.expect("start server");
    let token = server.auth_token().to_string();
    let stream_url = server.stream_url().to_string();
    let addr = stream_url
        .strip_prefix("http://")
        .and_then(|s| s.split('/').next())
        .expect("addr");
    assert!(addr.starts_with("127.0.0.1:"));

    let bearer_req = format!(
        "GET /stream HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nRange: bytes=4-9\r\nConnection: close\r\n\r\n"
    );
    let ok_resp = send_raw_http(addr, &bearer_req).await;
    assert!(ok_resp.starts_with("HTTP/1.1 206 Partial Content\r\n"));
    assert!(ok_resp.to_ascii_lowercase().contains("content-range: bytes 4-9/26\r\n"));
    assert!(ok_resp.ends_with("\r\n\r\nEFGHIJ"));

    let bad_tok_req = format!("GET /stream HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer wrong\r\nConnection: close\r\n\r\n");
    let bad_tok_resp = send_raw_http(addr, &bad_tok_req).await;
    assert!(bad_tok_resp.starts_with("HTTP/1.1 403 Forbidden\r\n"));

    let oob_req = format!(
        "GET /stream HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nRange: bytes=999-1000\r\nConnection: close\r\n\r\n"
    );
    let oob_resp = send_raw_http(addr, &oob_req).await;
    assert!(oob_resp.starts_with("HTTP/1.1 416 Range Not Satisfiable\r\n"));

    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_ssrf_public_ip_and_id_validation() {
    for blocked in [
        "127.0.0.1",
        "10.0.0.5",
        "172.16.5.4",
        "192.168.1.10",
        "169.254.169.254",
        "100.64.1.1",
        "224.0.0.1",
        "0.0.0.0",
        "::1",
        "fe80::1",
        "fc00::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
    ] {
        let ip: IpAddr = blocked.parse().expect("parse ip");
        assert!(!is_public_ip(ip), "expected non-public IP blocked: {blocked}");
    }
    assert!(is_public_ip("1.1.1.1".parse().expect("ip")));
    assert!(is_public_ip("2606:4700:4700::1111".parse().expect("ip")));

    assert!(validate_https_public_url("http://image.tmdb.org/t/p/w342/a.jpg").is_err());
    assert!(validate_https_public_url("https://127.0.0.1/admin").is_err());
    assert!(validate_https_public_url("https://localhost/api").is_err());
    assert!(validate_https_public_url("https://image.tmdb.org/t/p/w342/a.jpg").is_ok());
    assert_eq!(extract_host("https://Movies-API.accel.li/api/v2"), Some("movies-api.accel.li".into()));

    assert_eq!(validate_imdb_code("tt15239678"), Ok("tt15239678"));
    assert!(validate_imdb_code("../../account").is_err());
    assert!(validate_imdb_code("tt123").is_err());
    assert_eq!(validate_tmdb_id("693134"), Ok("693134"));
    assert!(validate_tmdb_id("693134/credits").is_err());

    let client = build_http_client().expect("build ssrf-safe client");
    assert!(fetch_image_bytes(&client, "https://evil.example.com/poster.jpg", &["yts.mx"]).await.is_err());
    assert!(fetch_image_bytes(&client, "http://image.tmdb.org/t/p/w342/x.jpg", &[]).await.is_err());
}

#[tokio::test]
async fn test_download_store_preserves_incomplete_and_enforces_quota() {
    let dir = unique_temp_dir("dl_mgr");
    std::fs::create_dir_all(dir.join("dune_part_2")).expect("create partial dir");
    let json = r#"[{
        "movie_id": "dune_part_2",
        "info_hash": "0123456789abcdef0123456789abcdef01234567",
        "title": "Dune: Part Two",
        "quality": "1080p",
        "total_gb": 48.5,
        "downloaded_gb": 12.0,
        "completed": false,
        "video_file": "Dune.Part.Two.mkv"
    }]"#;
    std::fs::write(dir.join("downloads.json"), json).expect("seed downloads.json");

    let mgr = DownloadManager::new(dir.clone()).await.expect("init DownloadManager");
    let items = mgr.snapshot_items();
    assert_eq!(items.len(), 1, "incomplete download must be preserved across restarts");
    assert_eq!(items[0].state, DownloadState::Paused);
    assert!((mgr.disk_usage_gb().0 - 12.0).abs() < 0.01);

    let extra_movie = Movie {
        id: "blade_runner".into(),
        imdb_code: "tt1856101".into(),
        title: "Blade Runner 2049".into(),
        year: 2017,
        rating: 8.0,
        runtime_mins: 164,
        director: "Denis Villeneuve".into(),
        genres: vec![],
        synopsis: String::new(),
        accent_rgb: [0, 0, 0],
        primary_rgb: [0, 0, 0],
        poster_url: None,
        backdrop_url: None,
        logo_url: None,
        sources: vec![],
    };
    let source = TorrentSource {
        quality: "2160p".into(),
        torrent_type: "web".into(),
        size: "4.0 GB".into(),
        seeds: 10,
        peers: 2,
        info_hash: "abcdef0123456789abcdef0123456789abcdef01".into(),
    };
    let err = mgr.start_download(&extra_movie, &source).await.expect_err("must enforce 50 GB quota");
    assert!(err.contains("quota"));

    assert!(mgr.remove_and_delete("../escape").await.is_err());
    mgr.remove_and_delete("dune_part_2").await.expect("delete incomplete entry");
    assert!(mgr.snapshot_items().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
