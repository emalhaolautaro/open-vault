use std::io::{Cursor, Write};

use openvault_core::subtitles::batch::language_code;
use openvault_core::subtitles::decode::{
    MAX_SRT_BYTES, MAX_ZIP_BYTES, decode_srt_bytes, extract_srt_from_zip,
    sanitize_filename_segment,
};
use openvault_core::subtitles::opensubtitles::build_query_url;
use openvault_core::subtitles::{
    DEFAULT_OPENSUBTITLES_URL, HASH_CHUNK_SIZE, OpenSubtitlesQuery,
    compute_opensubtitles_hash_from_chunks, parse_opensubtitles_json,
    parse_opensubtitles_json_variants, parse_yify_html, parse_yify_html_for_format,
    validate_download_url, validate_stremio_sub_url,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in entries {
            writer
                .start_file(*name, opts)
                .expect("start zip entry");
            writer.write_all(data).expect("write zip entry");
        }
        writer.finish().expect("finish zip archive");
    }
    buf
}

#[test]
fn parses_deduplicates_and_sorts_spanish_first() {
    let html = r#"
        <table>
          <tr>
            <td><span class="sub-lang">French</span></td>
            <td><a href="/subtitles/inception-2010-french-yify-101">French sub</a></td>
          </tr>
          <tr>
            <td><span class="sub-lang">English</span></td>
            <td><a href="/subtitles/inception-2010-english-yify-202">English sub</a></td>
          </tr>
          <tr>
            <td><span class="sub-lang">Spanish</span></td>
            <td><a href="/subtitles/inception-2010-spanish-yify-303">Spanish sub 1</a></td>
          </tr>
          <tr>
            <td><span class="sub-lang">spanish</span></td>
            <td><a href="/subtitles/inception-2010-spanish-yify-404">Spanish dup</a></td>
          </tr>
          <tr>
            <td><span class="sub-lang">Arabic</span></td>
            <td><a href='/subtitles/inception-2010-arabic-yify-505'>Arabic sub</a></td>
          </tr>
        </table>
    "#;

    let entries = parse_yify_html(html, "https://yifysubtitles.ch/");
    let langs: Vec<&str> = entries.iter().map(|e| e.language.as_str()).collect();
    assert_eq!(langs, vec!["Spanish", "English", "Arabic", "French"]);
    assert_eq!(
        entries[0].download_url,
        "https://yifysubtitles.ch/subtitle/inception-2010-spanish-yify-303.zip"
    );
    assert_eq!(entries[0].id, "inception-2010-spanish-yify-303");
}

#[test]
fn decodes_windows_1252_and_boms_preserving_spanish_chars() {
    // "¿Qué año? ¡Sí, acción!" in Windows-1252
    let win1252: &[u8] = &[
        0xBF, b'Q', b'u', 0xE9, b' ', b'a', 0xF1, b'o', b'?', b' ', 0xA1, b'S', 0xED, b',', b' ',
        b'a', b'c', b'c', b'i', 0xF3, b'n', b'!',
    ];
    assert_eq!(decode_srt_bytes(win1252), "¿Qué año? ¡Sí, acción!");

    let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
    utf8_bom.extend_from_slice("1\n00:00:01,000 --> 00:00:02,000\n¡Hola niño!\n".as_bytes());
    assert_eq!(
        decode_srt_bytes(&utf8_bom),
        "1\n00:00:01,000 --> 00:00:02,000\n¡Hola niño!\n"
    );

    // UTF-16 LE BOM + "Sí"
    let utf16_le: &[u8] = &[0xFF, 0xFE, b'S', 0x00, 0xED, 0x00];
    assert_eq!(decode_srt_bytes(utf16_le), "Sí");

    // UTF-16 BE BOM + "Sí"
    let utf16_be: &[u8] = &[0xFE, 0xFF, 0x00, b'S', 0x00, 0xED];
    assert_eq!(decode_srt_bytes(utf16_be), "Sí");
}

#[test]
fn extracts_srt_ignoring_macosx_and_zip_slip_names() {
    let srt_win1252: &[u8] = &[b'1', b'\n', 0xBF, b'H', b'o', b'l', b'a', b' ', b'n', b'i', 0xF1, b'o', b'?'];
    let zip_bytes = build_zip(&[
        ("__MACOSX/._movie.srt", b"garbage macos metadata"),
        ("__MACOSX/movie.srt", b"more macos metadata"),
        ("README.txt", b"not a subtitle"),
        ("../../evil.srt", srt_win1252),
    ]);

    let extracted = extract_srt_from_zip(&zip_bytes).expect("should extract safely in memory");
    assert_eq!(extracted, "1\n¿Hola niño?");
}

#[test]
fn rejects_zip_bombs_compressed_and_inflated() {
    let oversized_zip = vec![0u8; MAX_ZIP_BYTES + 1];
    assert!(extract_srt_from_zip(&oversized_zip).is_err());

    // Highly compressible 10 MiB + 4 KiB payload (deflates to ~11 KB, inflates past MAX_SRT_BYTES)
    let bomb_payload = vec![b'A'; MAX_SRT_BYTES + 4096];
    let bomb_zip = build_zip(&[("bomb.srt", &bomb_payload)]);
    assert!(bomb_zip.len() < MAX_ZIP_BYTES);
    assert!(extract_srt_from_zip(&bomb_zip).is_err());
}

#[test]
fn validates_download_urls_against_ssrf() {
    let base = "https://yifysubtitles.ch";

    assert!(validate_download_url(base, "https://yifysubtitles.ch/subtitle/movie.zip").is_ok());
    assert!(validate_download_url(base, "https://YIFYSUBTITLES.CH/subtitle/movie.zip").is_ok());

    assert!(validate_download_url(base, "http://yifysubtitles.ch/subtitle/movie.zip").is_err());
    assert!(validate_download_url(base, "file:///etc/passwd").is_err());
    assert!(validate_download_url(base, "https://127.0.0.1/subtitle/movie.zip").is_err());
    assert!(validate_download_url(base, "https://evil.example/subtitle/movie.zip").is_err());
    assert!(validate_download_url(base, "https://yifysubtitles.ch@evil.example/sub.zip").is_err());
    assert!(validate_download_url(base, "https://yifysubtitles.ch:8443/subtitle/movie.zip").is_err());
}

#[test]
fn sanitizes_filename_segments() {
    assert_eq!(sanitize_filename_segment("tt1375666").expect("valid"), "tt1375666");
    assert_eq!(sanitize_filename_segment("es-419").expect("valid"), "es-419");
    assert_eq!(sanitize_filename_segment("pt_BR").expect("valid"), "pt_BR");

    assert!(sanitize_filename_segment("").is_err());
    assert!(sanitize_filename_segment("..").is_err());
    assert!(sanitize_filename_segment("../evil").is_err());
    assert!(sanitize_filename_segment("sub/dir").is_err());
    assert!(sanitize_filename_segment("movie.srt").is_err());
}

#[test]
fn maps_yify_language_names_to_clean_codes() {
    assert_eq!(language_code("Spanish"), "es");
    assert_eq!(language_code("  spanish "), "es");
    assert_eq!(language_code("English"), "en");
    assert_eq!(language_code("Portuguese"), "pt");
    assert_eq!(language_code("Brazilian Portuguese"), "pt");
    assert_eq!(language_code("French"), "fr");
    assert_eq!(language_code("German"), "de");
    assert_eq!(language_code("Italian"), "it");
    assert_eq!(language_code("Japanese"), "ja");
    assert_eq!(language_code("Korean"), "ko");
    assert_eq!(language_code("Arabic"), "arabic");
    assert_eq!(language_code("Chinese (Simplified)"), "chinese__simplified");
    assert_eq!(language_code("   "), "und");
    assert!(sanitize_filename_segment(&language_code("Chinese (Simplified)")).is_ok());
}

#[test]
fn parses_opensubtitles_json_deduplicates_and_orders_es_then_en() {
    let json = r#"{
        "subtitles": [
            {"id": "1", "lang": "fre", "url": "https://subs5.strem.io/fre/1.srt"},
            {"id": "2", "lang": "eng", "url": "https://subs5.strem.io/eng/2.srt"},
            {"id": "3", "lang": "por", "url": "https://subs5.strem.io/por/3.srt"},
            {"id": "4", "lang": "pob", "url": "https://subs5.strem.io/pob/4.srt"},
            {"id": "5", "lang": "spa", "url": "https://subs5.strem.io/spa/5.srt"},
            {"id": "6", "lang": "spa", "url": "https://subs5.strem.io/spa/6.srt"},
            {"id": "7", "lang": "ara", "url": "https://subs5.strem.io/ara/7.srt"}
        ]
    }"#;

    let entries = parse_opensubtitles_json(json).expect("valid opensubtitles json");
    let langs: Vec<&str> = entries.iter().map(|e| e.language.as_str()).collect();
    assert_eq!(langs, vec!["Spanish", "English", "Ara", "French", "Portuguese"]);
    assert_eq!(entries[0].id, "5");
    assert_eq!(entries[0].download_url, "https://subs5.strem.io/spa/5.srt");
    assert_eq!(entries[1].id, "2");
}

#[test]
fn parses_opensubtitles_json_variants_keeps_up_to_three_spanish_then_english() {
    let json = r#"{
        "subtitles": [
            {"id": "f1", "lang": "fre", "url": "https://subs5.strem.io/fre/1.srt"},
            {"id": "e1", "lang": "eng", "url": "https://subs5.strem.io/eng/1.srt"},
            {"id": "s1", "lang": "spa", "url": "https://subs5.strem.io/spa/1.srt"},
            {"id": "s2", "lang": "spa", "url": "https://subs5.strem.io/spa/2.srt"},
            {"id": "e2", "lang": "eng", "url": "https://subs5.strem.io/eng/2.srt"},
            {"id": "s3", "lang": "spa", "url": "https://subs5.strem.io/spa/3.srt"},
            {"id": "s4", "lang": "spa", "url": "https://subs5.strem.io/spa/4.srt"}
        ]
    }"#;

    let entries = parse_opensubtitles_json_variants(json, 3).expect("valid opensubtitles json");
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    let langs: Vec<&str> = entries.iter().map(|e| e.language.as_str()).collect();
    assert_eq!(ids, vec!["s1", "s2", "s3", "e1", "e2", "f1"]);
    assert_eq!(
        langs,
        vec!["Spanish", "Spanish", "Spanish", "English", "English", "French"]
    );
}

#[test]
fn validates_stremio_sub_urls_against_ssrf() {
    let base = DEFAULT_OPENSUBTITLES_URL;

    assert!(
        validate_stremio_sub_url(base, "https://opensubtitles-v3.strem.io/subtitles/movie/tt1375666.json")
            .is_ok()
    );
    assert!(
        validate_stremio_sub_url(base, "https://subs5.strem.io/en/download/subencoding-utf8/file/123")
            .is_ok()
    );

    assert!(validate_stremio_sub_url(base, "http://subs5.strem.io/file/123.srt").is_err());
    assert!(validate_stremio_sub_url(base, "https://localhost/file/123.srt").is_err());
    assert!(validate_stremio_sub_url(base, "https://127.0.0.1/file/123.srt").is_err());
    assert!(validate_stremio_sub_url(base, "https://evil.example/file/123.srt").is_err());
    assert!(
        validate_stremio_sub_url(base, "https://opensubtitles-v3.strem.io@evil.example/sub.srt")
            .is_err()
    );
    assert!(validate_stremio_sub_url(base, "https://subs5.strem.io:8443/file/123.srt").is_err());
}

#[test]
fn computes_opensubtitles_hash_deterministically_and_rejects_small_inputs() {
    let chunk_len = HASH_CHUNK_SIZE as usize;
    let mut head = vec![0u8; chunk_len];
    let mut tail = vec![0u8; chunk_len];

    // Put known 64-bit LE values at the start of head and tail.
    head[..8].copy_from_slice(&0x0102_0304_0506_0708u64.to_le_bytes());
    tail[..8].copy_from_slice(&0x0010_0020_0030_0040u64.to_le_bytes());

    let file_size: u64 = 1_048_576; // 1 MiB
    let expected = file_size
        .wrapping_add(0x0102_0304_0506_0708)
        .wrapping_add(0x0010_0020_0030_0040);
    let hash = compute_opensubtitles_hash_from_chunks(file_size, &head, &tail)
        .expect("valid hash");
    assert_eq!(hash, format!("{expected:016x}"));
    assert_eq!(hash.len(), 16);

    // Rejects files smaller than HASH_CHUNK_SIZE and undersized chunks.
    assert!(compute_opensubtitles_hash_from_chunks(HASH_CHUNK_SIZE - 1, &head, &tail).is_err());
    assert!(compute_opensubtitles_hash_from_chunks(file_size, &head[..100], &tail).is_err());
    assert!(compute_opensubtitles_hash_from_chunks(file_size, &head, &tail[..100]).is_err());
}

#[test]
fn opensubtitles_variants_ranks_hash_match_then_bluray_and_demotes_cam_rips() {
    let json = r#"{
        "subtitles": [
            {
                "id": "ts-old",
                "lang": "spa",
                "url": "https://subs5.strem.io/spa/ts.srt",
                "movieReleaseName": "The.Dark.Knight.2008.TELESYNC.XviD",
                "subtitleFileName": "The Dark Knight.Ts.srt"
            },
            {
                "id": "dvdscr-cd1",
                "lang": "spa",
                "url": "https://subs5.strem.io/spa/cd1.srt",
                "movieReleaseName": "The.Dark.Knight.DVDSCR.CD1",
                "subtitleFileName": "opt-tdka-cd1.srt"
            },
            {
                "id": "neutral-1",
                "lang": "spa",
                "url": "https://subs5.strem.io/spa/neutral.srt",
                "movieReleaseName": "The Dark Knight 2008"
            },
            {
                "id": "yify-1080p",
                "lang": "spa",
                "url": "https://subs5.strem.io/spa/yify.srt",
                "releaseFormat": "BluRay",
                "releaseGroup": "YIFY",
                "movieReleaseName": "The.Dark.Knight.2008.1080p.BluRay.x264.YIFY"
            },
            {
                "id": "exact-hash",
                "lang": "spa",
                "url": "https://subs5.strem.io/spa/hash.srt",
                "m": "h",
                "movieReleaseName": "The.Dark.Knight.2008.1080p.BluRay.YTS"
            }
        ]
    }"#;

    let entries = parse_opensubtitles_json_variants(json, 3).expect("valid opensubtitles json");
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, vec!["exact-hash", "yify-1080p", "neutral-1"]);
}

#[test]
fn builds_opensubtitles_query_url_with_hash_size_and_filename() {
    let url = build_query_url(
        DEFAULT_OPENSUBTITLES_URL,
        OpenSubtitlesQuery {
            imdb_code: "tt0468569",
            video_hash: Some("8e245d9679d31e12"),
            video_size: Some(2_147_483_648),
            filename: Some("dir/The.Dark.Knight.2008.1080p.BluRay.x264.YIFY.mp4"),
            max_per_lang: 3,
        },
    )
    .expect("valid query url");
    assert_eq!(
        url,
        "https://opensubtitles-v3.strem.io/subtitles/movie/tt0468569/videoHash=8e245d9679d31e12&videoSize=2147483648&filename=The.Dark.Knight.2008.1080p.BluRay.x264.YIFY.mp4.json"
    );
}

#[test]
fn yts_subs_selects_highest_rated_and_uses_subtitles_cdn_url() {
    let html = r#"
        <table>
            <tr data-id="1">
                <td class="rating-cell"><span class="label">0</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/the-dark-knight-2008-spanish-yify-100">low</a></td>
            </tr>
            <tr data-id="2">
                <td class="rating-cell"><span class="label label-success">14</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/the-dark-knight-2008-spanish-yify-200">high</a></td>
            </tr>
            <tr data-id="3">
                <td class="rating-cell"><span class="label label-danger">-2</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/the-dark-knight-2008-spanish-yify-300">bad</a></td>
            </tr>
        </table>
    "#;

    let entries = parse_yify_html(html, "https://yts-subs.com");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, "the-dark-knight-2008-spanish-yify-200");
    assert_eq!(
        entries[0].download_url,
        "https://subtitles.yts-subs.com/subtitles/the-dark-knight-2008-spanish-yify-200.zip"
    );
    assert!(validate_download_url("https://yts-subs.com", &entries[0].download_url).is_ok());
    assert!(validate_download_url("https://yts-subs.com", "https://evil.yts-subs.com/a.zip").is_err());
}

#[test]
fn yts_subs_prefers_matching_movie_format_over_mismatch_across_all_languages() {
    let html = r#"
        <table>
            <tr>
                <td class="rating-cell"><span class="label">25</span></td>
                <td><span class="sub-lang">Japanese</span></td>
                <td><a href="/subtitles/tdk-japanese-webrip-1"><span class="text-muted">subtitle</span> The.Dark.Knight.2008.720p.WEBRip</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">3</span></td>
                <td><span class="sub-lang">Japanese</span></td>
                <td><a href="/subtitles/tdk-japanese-bluray-2"><span class="text-muted">subtitle</span> The.Dark.Knight.2008.1080p.BluRay.x264.YIFY</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">50</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/tdk-spanish-dvdscr-1">The.Dark.Knight.2008.DVDSCR.CD1</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">12</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/tdk-spanish-webrip-2">The.Dark.Knight.2008.1080p.WEBRip</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">2</span></td>
                <td><span class="sub-lang">Spanish</span></td>
                <td><a href="/subtitles/tdk-spanish-bluray-3">The.Dark.Knight.2008.1080p.BluRay.YIFY</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">40</span></td>
                <td><span class="sub-lang">English</span></td>
                <td><a href="/subtitles/tdk-english-cam-1">The.Dark.Knight.2008.HDCAM.PROLOGUE</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">5</span></td>
                <td><span class="sub-lang">English</span></td>
                <td><a href="/subtitles/tdk-english-bluray-2">The.Dark.Knight.2008.1080p.BluRay.YTS</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">18</span></td>
                <td><span class="sub-lang">French</span></td>
                <td><a href="/subtitles/tdk-french-web-1">The.Dark.Knight.2008.1080p.WEB-DL</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">1</span></td>
                <td><span class="sub-lang">French</span></td>
                <td><a href="/subtitles/tdk-french-bluray-2">The.Dark.Knight.2008.1080p.BluRay.x264.YIFY</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">30</span></td>
                <td><span class="sub-lang">Portuguese</span></td>
                <td><a href="/subtitles/tdk-portuguese-ts-1">The.Dark.Knight.2008.TELESYNC</a></td>
            </tr>
            <tr>
                <td class="rating-cell"><span class="label">4</span></td>
                <td><span class="sub-lang">Portuguese</span></td>
                <td><a href="/subtitles/tdk-portuguese-bluray-2">The.Dark.Knight.2008.1080p.BluRay.YIFY</a></td>
            </tr>
        </table>
    "#;

    let movie_format = Some("The.Dark.Knight.2008.1080p.BluRay.x264.YIFY.mp4");
    let entries = parse_yify_html_for_format(html, "https://yts-subs.com", movie_format);
    let langs: Vec<&str> = entries.iter().map(|e| e.language.as_str()).collect();
    let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();

    assert_eq!(langs, vec!["Spanish", "English", "French", "Japanese", "Portuguese"]);
    assert_eq!(
        ids,
        vec![
            "tdk-spanish-bluray-3",
            "tdk-english-bluray-2",
            "tdk-french-bluray-2",
            "tdk-japanese-bluray-2",
            "tdk-portuguese-bluray-2",
        ]
    );
}
