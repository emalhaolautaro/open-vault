use std::time::{SystemTime, UNIX_EPOCH};

use openvault_core::torrent::{
    LocalStreamServer, RangeError, build_magnet, is_allowed_video_file, parse_byte_range,
    safe_delete_download_dir, sanitize_movie_id, select_largest_video_file, validate_info_hash,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn unique_temp_dir(label: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "openvault_torrent_{label}_{}_{nanos}",
        std::process::id()
    ))
}

#[test]
fn test_validate_info_hash() {
    let v1 = "A1B2C3D4E5F60718293A4B5C6D7E8F9012345678";
    assert_eq!(validate_info_hash(v1), Ok(v1.to_ascii_lowercase()));

    let v2 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(validate_info_hash(v2), Ok(v2.to_string()));

    assert!(validate_info_hash("short").is_err());
    assert!(validate_info_hash("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").is_err());
    assert!(validate_info_hash(&format!("{v1}&tr=http://evil")).is_err());
}

#[test]
fn test_is_allowed_video_file() {
    for ok in ["movie.mp4", "CLIP.MKV", "dir/sub.webm", "a.avi", "b.MOV"] {
        assert!(is_allowed_video_file(ok), "expected allowed: {ok}");
    }
    for bad in [
        "payload.exe",
        "run.sh",
        "script.bat",
        "evil.lnk",
        "screen.scr",
        "noext",
    ] {
        assert!(!is_allowed_video_file(bad), "expected blocked: {bad}");
    }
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
    assert!(std::fs::create_dir_all(&valid_sub).is_ok());
    assert!(std::fs::write(valid_sub.join("video.mp4"), b"data").is_ok());

    assert!(safe_delete_download_dir(&root, "..").is_err());
    assert!(safe_delete_download_dir(&root, "../other").is_err());
    assert!(root.exists());

    assert!(safe_delete_download_dir(&root, "movie_42").is_ok());
    assert!(!valid_sub.exists());
    assert!(root.exists());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_build_magnet_and_select_largest_video_file() {
    let v1 = "0123456789abcdef0123456789abcdef01234567";
    let Ok(uri) = build_magnet(v1, "Big Buck Bunny") else {
        panic!("expected valid magnet");
    };
    assert!(uri.starts_with(&format!("magnet:?xt=urn:btih:{v1}&dn=Big%20Buck%20Bunny&tr=")));
    assert!(build_magnet("bad", "Title").is_err());

    let files = [
        (0, "setup.exe", 9_000_000_000),
        (1, "archive.bin", 8_000_000_000),
        (2, "sample.mp4", 50_000_000),
        (3, "feature.mkv", 2_500_000_000),
    ];
    assert_eq!(select_largest_video_file(&files), Some(3));
    assert_eq!(select_largest_video_file(&[(0, "evil.exe", 100)]), None);
}

#[test]
fn test_parse_byte_range() {
    assert_eq!(parse_byte_range("bytes=0-1023", 4096), Ok((0, 1023)));
    assert_eq!(parse_byte_range("bytes=500-", 1000), Ok((500, 999)));
    assert_eq!(parse_byte_range("bytes=-200", 1000), Ok((800, 999)));
    assert_eq!(
        parse_byte_range("bytes=1000-1500", 1000),
        Err(RangeError::Unsatisfiable)
    );
    assert_eq!(
        parse_byte_range("bytes=500-100", 1000),
        Err(RangeError::Unsatisfiable)
    );
    assert_eq!(
        parse_byte_range("items=0-10", 1000),
        Err(RangeError::InvalidSyntax)
    );
}

async fn send_raw_http(addr: &str, req: &str) -> String {
    let Ok(mut stream) = TcpStream::connect(addr).await else {
        panic!("failed to connect to {addr}");
    };
    assert!(stream.write_all(req.as_bytes()).await.is_ok());
    let mut resp = Vec::new();
    assert!(stream.read_to_end(&mut resp).await.is_ok());
    String::from_utf8_lossy(&resp).into_owned()
}

#[tokio::test]
async fn test_local_stream_server_range_and_auth() {
    let dir = unique_temp_dir("stream_srv");
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let file_path = dir.join("clip.mp4");
    assert!(std::fs::write(&file_path, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ").is_ok());

    let Ok(server) = LocalStreamServer::serve_file(file_path.clone()).await else {
        panic!("failed to start LocalStreamServer");
    };
    let url = server.url().to_string();
    let stripped = url.strip_prefix("http://").unwrap_or("");
    let Some((addr, path)) = stripped.split_once('/') else {
        panic!("malformed server url: {url}");
    };
    assert!(addr.starts_with("127.0.0.1:"));

    let ok_req = format!("GET /{path} HTTP/1.1\r\nHost: {addr}\r\nRange: bytes=4-9\r\n\r\n");
    let ok_resp = send_raw_http(addr, &ok_req).await;
    assert!(ok_resp.starts_with("HTTP/1.1 206 Partial Content\r\n"));
    assert!(ok_resp.contains("Content-Range: bytes 4-9/26\r\n"));
    assert!(!ok_resp.to_ascii_lowercase().contains("access-control-allow-origin"));
    assert!(ok_resp.ends_with("\r\n\r\nEFGHIJ"));

    let bad_tok_req = format!("GET /deadbeef/stream HTTP/1.1\r\nHost: {addr}\r\n\r\n");
    let bad_tok_resp = send_raw_http(addr, &bad_tok_req).await;
    assert!(bad_tok_resp.starts_with("HTTP/1.1 403 Forbidden\r\n"));

    let oob_req = format!("GET /{path} HTTP/1.1\r\nHost: {addr}\r\nRange: bytes=999-1000\r\n\r\n");
    let oob_resp = send_raw_http(addr, &oob_req).await;
    assert!(oob_resp.starts_with("HTTP/1.1 416 Range Not Satisfiable\r\n"));

    drop(server);
    let _ = std::fs::remove_dir_all(&dir);
}
