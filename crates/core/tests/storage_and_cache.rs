use image::{ImageFormat, Rgb, RgbImage};
use openvault_core::cache::{ImageCache, extract_palette, vhs_asset_key};
use openvault_core::models::{Movie, WatchProgress};
use openvault_core::ports::LibraryStore;
use openvault_core::storage::{FileSecretStore, SecretStore, SessionDir};
use openvault_core::store::JsonLibraryStore;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temp_path(label: &str) -> PathBuf {
    let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("open-vault-test-{}-{}-{n}", std::process::id(), label))
}

fn sample_movie(id: &str) -> Movie {
    Movie {
        id: id.to_string(),
        imdb_code: "tt15239678".to_string(),
        title: "Dune: Parte Dos".to_string(),
        year: 2024,
        rating: 8.6,
        runtime_mins: 166,
        director: "Denis Villeneuve".to_string(),
        genres: vec!["Sci-Fi".to_string()],
        synopsis: "Arrakis.".to_string(),
        accent_rgb: [220, 170, 90],
        primary_rgb: [24, 28, 36],
        poster_url: None,
        backdrop_url: None,
        logo_url: None,
        sources: Vec::new(),
    }
}

#[test]
fn session_dir_creates_and_cleans_up_on_drop() {
    let dir_path = unique_temp_path("session");
    {
        let session = SessionDir::new_at(dir_path.clone()).expect("session dir should be created");
        assert!(session.path().exists());
        let marker = session.path().join("temp.bin");
        fs::write(&marker, b"ephemeral").expect("should write temp file");
        assert!(marker.exists());
    }
    assert!(!dir_path.exists(), "session dir must be removed on drop");
}

#[test]
fn file_secret_store_roundtrip() {
    let root = unique_temp_path("secrets");
    let store = FileSecretStore::new_at(root.join("secrets.json"));

    assert_eq!(store.get("tmdb_api_key"), None);
    store.set("tmdb_api_key", "abc123").expect("set secret");
    assert_eq!(store.get("tmdb_api_key").as_deref(), Some("abc123"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(store.path()).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    store.delete("tmdb_api_key").expect("delete secret");
    assert_eq!(store.get("tmdb_api_key"), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn json_library_store_persists_and_cleans_vhs_poster() {
    let root = unique_temp_path("library");
    let lib_path = root.join("library.json");
    let vhs_dir = root.join("vhs-cache");
    let movie = sample_movie("dune-2");

    {
        let mut store = JsonLibraryStore::with_vhs_dir(lib_path.clone(), vhs_dir.clone());
        assert!(store.toggle_favorite(movie.clone()));
        store.upsert_progress(WatchProgress {
            movie_id: movie.id.clone(),
            title: movie.title.clone(),
            position_secs: 900,
            duration_secs: 9960,
            quality: "1080p".to_string(),
            subtitle_lang: "Español".to_string(),
        });
    }

    fs::create_dir_all(&vhs_dir).expect("create vhs dir");
    let poster_file = vhs_dir.join(format!("{}.img", vhs_asset_key(&movie.id, "poster")));
    fs::write(&poster_file, b"poster-bytes").expect("write vhs poster");

    let mut reloaded = JsonLibraryStore::with_vhs_dir(lib_path, vhs_dir);
    assert!(reloaded.is_favorite(&movie.id));
    assert_eq!(reloaded.favorites().len(), 1);
    assert_eq!(reloaded.continue_watching().len(), 1);

    assert!(!reloaded.toggle_favorite(movie));
    assert!(!poster_file.exists(), "VHS poster must be removed on unfavorite");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn image_cache_enforces_max_capacity_bound() {
    let root = unique_temp_path("cache");
    let mut cache = ImageCache::new(root.join("ephemeral"), root.join("vhs"), 3);

    for i in 0..5 {
        cache.insert_ephemeral(&format!("img-{i}"), vec![i as u8; 16]);
    }

    assert_eq!(cache.len(), 3);
    assert!(!cache.contains_in_memory("img-0"));
    assert!(!cache.contains_in_memory("img-1"));
    assert!(cache.contains_in_memory("img-2"));
    assert!(cache.contains_in_memory("img-3"));
    assert!(cache.contains_in_memory("img-4"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extract_palette_reads_valid_png() {
    let mut img = RgbImage::from_pixel(4, 4, Rgb([20, 40, 80]));
    img.put_pixel(1, 1, Rgb([240, 120, 20]));

    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).expect("encode png");

    let (primary, accent) = extract_palette(buf.get_ref()).expect("palette extracted");
    assert_ne!(primary, [0, 0, 0]);
    assert_eq!(accent, [240, 120, 20]);
}
