use std::io::{Cursor, Write};

use openvault_core::subtitles::batch::language_code;
use openvault_core::subtitles::decode::{
    MAX_SRT_BYTES, MAX_ZIP_BYTES, decode_srt_bytes, extract_srt_from_zip,
    sanitize_filename_segment,
};
use openvault_core::subtitles::{parse_yify_html, validate_download_url};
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
    assert_eq!(langs, vec!["Spanish", "Arabic", "English", "French"]);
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
