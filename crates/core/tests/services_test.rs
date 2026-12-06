use openvault_core::models::{DownloadItem, DownloadState, SearchFilter, SortOrder, WatchProgress};
use openvault_core::services::AppServices;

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
    assert!(by_seeds
        .windows(2)
        .all(|w| w[0].max_seeds() >= w[1].max_seeds()));
}

#[test]
fn library_favorite_toggle_and_history() {
    let mut services = AppServices::mock();
    let movie = services
        .catalog
        .get_by_id("akira")
        .expect("akira should exist in mock catalog");

    assert!(!services.library.is_favorite(&movie.id));
    assert!(services.library.toggle_favorite(movie.clone()));
    assert!(services.library.is_favorite(&movie.id));
    assert!(!services.library.toggle_favorite(movie.clone()));
    assert!(!services.library.is_favorite(&movie.id));

    let initial_history = services.library.continue_watching().len();
    assert!(initial_history >= 2);
    services.library.remove_progress("dune-2");
    assert_eq!(services.library.continue_watching().len(), initial_history - 1);

    services.library.clear_history();
    assert!(services.library.continue_watching().is_empty());
}

#[test]
fn downloads_enqueue_pause_and_remove() {
    let mut services = AppServices::mock();
    let movie = services
        .catalog
        .get_by_id("akira")
        .expect("akira should exist");
    let source = movie
        .sources
        .first()
        .expect("akira should have torrent sources");

    let before = services.downloads.items().len();
    services.downloads.enqueue(&movie, source);
    assert_eq!(services.downloads.items().len(), before + 1);

    // Duplicate enqueue is ignored
    services.downloads.enqueue(&movie, source);
    assert_eq!(services.downloads.items().len(), before + 1);

    services.downloads.toggle_pause(&movie.id);
    let paused = services
        .downloads
        .items()
        .into_iter()
        .find(|i| i.movie_id == movie.id)
        .expect("enqueued item should exist");
    assert_eq!(paused.state, DownloadState::Paused);

    services.downloads.toggle_pause(&movie.id);
    let resumed = services
        .downloads
        .items()
        .into_iter()
        .find(|i| i.movie_id == movie.id)
        .expect("resumed item should exist");
    assert!(matches!(resumed.state, DownloadState::Downloading { .. }));

    services.downloads.cancel_or_remove(&movie.id);
    assert_eq!(services.downloads.items().len(), before);

    let (used, total) = services.downloads.disk_usage_gb();
    assert!(used > 0.0 && total > used);
}

#[test]
fn progress_and_subtitles_helpers() {
    let services = AppServices::mock();
    let subs = services.subtitles.available_for("tt15239678");
    assert!(subs.iter().any(|s| s.active));

    let wp = WatchProgress {
        movie_id: "m1".to_string(),
        title: "Test".to_string(),
        position_secs: 3600,
        duration_secs: 7200,
        quality: "1080p".to_string(),
        subtitle_lang: "Español (Latino)".to_string(),
    };
    assert!((wp.progress_ratio() - 0.5).abs() < f32::EPSILON);
    assert_eq!(wp.remaining_label(), "1h 0m restantes");

    let zero_wp = WatchProgress {
        duration_secs: 0,
        position_secs: 10,
        ..wp
    };
    assert_eq!(zero_wp.progress_ratio(), 0.0);
    assert_eq!(zero_wp.remaining_label(), "Finalizada");

    let dl = DownloadItem {
        movie_id: "m1".to_string(),
        title: "Test".to_string(),
        quality: "1080p".to_string(),
        downloaded_gb: 2.5,
        total_gb: 5.0,
        state: DownloadState::Paused,
    };
    assert!((dl.progress_ratio() - 0.5).abs() < f32::EPSILON);

    assert_eq!(SortOrder::ALL.len(), 4);
    assert_eq!(SortOrder::Seeds.to_string(), "Más seeds");
}
