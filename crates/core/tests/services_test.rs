use std::fs;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use openvault_core::models::{
    DownloadItem, DownloadState, Movie, SearchFilter, SortOrder, WatchProgress,
};
use openvault_core::ports::{BoxFuture, LibraryStore, VideoBackend};
use openvault_core::services::AppServices;
use openvault_core::store::{InMemoryLibraryStore, JsonLibraryStore};

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[test]
fn catalog_search_filters_and_sorts() {
    let services = AppServices::mock();

    let by_director = services.catalog.search(&SearchFilter {
        query: "Villeneuve".to_string(),
        ..Default::default()
    });
    assert_eq!(by_director.len(), 3);

    let by_genre_year = services.catalog.search(&SearchFilter {
        genre: Some("Ciencia Ficción".to_string()),
        year: Some(2014),
        quality: Some("2160p".to_string()),
        sort: SortOrder::Rating,
        ..Default::default()
    });
    assert_eq!(by_genre_year.len(), 1);
    assert_eq!(by_genre_year[0].id, "interstellar");

    let by_rating = services.catalog.search(&SearchFilter {
        sort: SortOrder::Rating,
        ..Default::default()
    });
    assert!(by_rating.windows(2).all(|w| w[0].rating >= w[1].rating));

    let by_year = services.catalog.search(&SearchFilter {
        sort: SortOrder::Year,
        ..Default::default()
    });
    assert!(by_year.windows(2).all(|w| w[0].year >= w[1].year));

    let by_title = services.catalog.search(&SearchFilter {
        sort: SortOrder::Title,
        ..Default::default()
    });
    assert!(by_title
        .windows(2)
        .all(|w| w[0].title.to_lowercase() <= w[1].title.to_lowercase()));

    let by_seeds = services.catalog.search(&SearchFilter {
        sort: SortOrder::Seeds,
        ..Default::default()
    });
    assert!(by_seeds.windows(2).all(|w| w[0].max_seeds() >= w[1].max_seeds()));
}

#[test]
fn library_favorite_toggle_slices_and_throttled_flush() {
    let mut mock = AppServices::mock();
    let movie: Movie = mock.catalog.get_by_id("akira").expect("akira should exist");

    assert!(!mock.library.is_favorite(&movie.id));
    assert!(mock.library.toggle_favorite(movie.clone()));
    assert!(mock.library.is_favorite(&movie.id));
    assert!(!mock.library.toggle_favorite(movie.clone()));

    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("ov-store-throttle-{}-{n}", std::process::id()));
    let lib_path = root.join("library.json");

    {
        let mut store = JsonLibraryStore::new_at(lib_path.clone());
        store.upsert_progress_in_memory(WatchProgress {
            movie_id: movie.id.clone(),
            title: movie.title.clone(),
            position_secs: 120,
            duration_secs: 7440,
            quality: "1080p".to_string(),
            subtitle_lang: "es".to_string(),
        });
        assert_eq!(store.continue_watching().len(), 1);
        assert!(!lib_path.exists(), "in-memory progress must not hit disk until flush/drop");

        store.flush();
        assert!(lib_path.exists(), "flush must atomically persist library.json");

        store.upsert_progress_in_memory(WatchProgress {
            movie_id: movie.id.clone(),
            title: movie.title.clone(),
            position_secs: 420,
            duration_secs: 7440,
            quality: "1080p".to_string(),
            subtitle_lang: "es".to_string(),
        });
    }

    let reloaded = JsonLibraryStore::new_at(lib_path);
    assert_eq!(reloaded.continue_watching()[0].position_secs, 420);
    let _ = fs::remove_dir_all(&root);

    let mut mem = InMemoryLibraryStore::default();
    assert!(mem.favorites().is_empty());
    assert!(mem.toggle_favorite(movie));
    assert_eq!(mem.favorites().len(), 1);
}

#[test]
fn downloads_and_models_helpers() {
    let mut services = AppServices::mock();
    let movie = services.catalog.get_by_id("akira").expect("akira exists");
    let source = movie.sources.first().expect("akira has torrent sources");

    let before = services.downloads.items().len();
    services.downloads.enqueue(&movie, source);
    services.downloads.enqueue(&movie, source);
    assert_eq!(services.downloads.items().len(), before + 1);

    services.downloads.toggle_pause(&movie.id);
    let paused = services
        .downloads
        .items()
        .into_iter()
        .find(|i| i.movie_id == movie.id)
        .expect("enqueued item exists");
    assert_eq!(paused.state, DownloadState::Paused);

    services.downloads.cancel_or_remove(&movie.id);
    assert_eq!(services.downloads.items().len(), before);

    let subs = services.subtitles.available_for("tt15239678");
    assert!(subs.iter().any(|s| s.active));

    let dl = DownloadItem {
        movie_id: "m1".to_string(),
        title: "Test".to_string(),
        quality: "1080p".to_string(),
        downloaded_gb: 2.5,
        total_gb: 5.0,
        state: DownloadState::Paused,
    };
    assert!((dl.progress_ratio() - 0.5).abs() < f32::EPSILON);
}

#[derive(Default)]
struct DummyEmbeddedBackend {
    alive: AtomicBool,
    paused: AtomicBool,
    pos: AtomicI64,
    sid: AtomicU32,
}

impl VideoBackend for DummyEmbeddedBackend {
    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Relaxed)
    }
    fn is_embedded(&self) -> bool {
        true
    }
    fn set_paused(&self, paused: bool) -> BoxFuture<'_, Result<(), String>> {
        self.paused.store(paused, Ordering::Relaxed);
        Box::pin(async { Ok(()) })
    }
    fn toggle_pause(&self) -> BoxFuture<'_, Result<(), String>> {
        let next = !self.paused.fetch_xor(true, Ordering::Relaxed);
        let _ = next;
        Box::pin(async { Ok(()) })
    }
    fn seek_relative(&self, delta_secs: i64) -> BoxFuture<'_, Result<(), String>> {
        self.pos.fetch_add(delta_secs, Ordering::Relaxed);
        Box::pin(async { Ok(()) })
    }
    fn set_subtitle(&self, sid: Option<u32>) -> BoxFuture<'_, Result<(), String>> {
        self.sid.store(sid.unwrap_or(0), Ordering::Relaxed);
        Box::pin(async { Ok(()) })
    }
    fn poll_progress(&self) -> BoxFuture<'_, Option<(u64, u64)>> {
        let p = self.pos.load(Ordering::Relaxed).max(0) as u64;
        Box::pin(async move { Some((p, 3600)) })
    }
    fn stop(&self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

#[tokio::test]
async fn video_backend_trait_object_is_send_sync_and_embedded_ready() {
    let raw = Arc::new(DummyEmbeddedBackend {
        alive: AtomicBool::new(true),
        paused: AtomicBool::new(false),
        pos: AtomicI64::new(100),
        sid: AtomicU32::new(0),
    });
    let backend: Arc<dyn VideoBackend> = raw;
    assert!(backend.is_embedded());
    assert!(backend.is_alive());

    let b2 = Arc::clone(&backend);
    tokio::spawn(async move {
        b2.seek_relative(15).await.expect("seek");
        b2.set_subtitle(Some(2)).await.expect("sub");
        b2.toggle_pause().await.expect("pause");
    })
    .await
    .expect("join");

    assert_eq!(backend.poll_progress().await, Some((115, 3600)));
    backend.stop();
    assert!(!backend.is_alive());
}
