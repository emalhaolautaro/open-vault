use openvault_core::models::{Movie, SearchFilter, SortOrder};
use openvault_core::providers::tmdb::{
    TMDB_GENRES, apply_movie_details, filter_and_sort_movies, genre_id_to_name, genre_name_to_id,
    map_discover_sort, parse_find_response, parse_movie_details, parse_movie_list,
};
use openvault_core::providers::yts::{parse_movies_response, parse_sources_for_imdb};

#[test]
fn yts_deserializes_sample_payload() {
    let payload = r#"{
        "status": "ok",
        "data": {
            "movie_count": 1,
            "movies": [
                {
                    "id": 42001,
                    "imdb_code": "tt15239678",
                    "title": "Dune: Part Two",
                    "year": 2024,
                    "rating": 8.6,
                    "runtime": 166,
                    "genres": ["Action", "Adventure", "Sci-Fi"],
                    "summary": "Short summary.",
                    "description_full": "Paul Atreides unites with Chani and the Fremen.",
                    "medium_cover_image": "https://img.example/med.jpg",
                    "large_cover_image": "https://img.example/large.jpg",
                    "background_image_original": "https://img.example/bg.jpg",
                    "torrents": [
                        {
                            "hash": "AABBCC112233",
                            "quality": "1080p",
                            "type": "bluray",
                            "seeds": 1420,
                            "peers": 310,
                            "size": "2.65 GB"
                        }
                    ]
                }
            ]
        }
    }"#;

    let movies = parse_movies_response(payload).expect("valid YTS response");
    assert_eq!(movies.len(), 1);
    let movie = &movies[0];
    assert_eq!(movie.id, "yts-42001");
    assert_eq!(movie.imdb_code, "tt15239678");
    assert_eq!(movie.title, "Dune: Part Two");
    assert_eq!(movie.year, 2024);
    assert_eq!(movie.poster_url.as_deref(), Some("https://img.example/large.jpg"));
    assert_eq!(movie.backdrop_url.as_deref(), Some("https://img.example/bg.jpg"));
    assert_eq!(movie.sources.len(), 1);
    assert_eq!(movie.sources[0].info_hash, "AABBCC112233");
    assert_eq!(movie.sources[0].seeds, 1420);
}

#[test]
fn yts_handles_null_movies_list() {
    let payload = r#"{"status": "ok", "data": {"movie_count": 0, "movies": null}}"#;
    let movies = parse_movies_response(payload).expect("empty YTS response");
    assert!(movies.is_empty());
}

#[test]
fn tmdb_find_and_details_enrich_movie() {
    let find_json = r#"{
        "movie_results": [
            { "id": 693134, "title": "Duna: Parte Dos" }
        ]
    }"#;

    let tmdb_id = parse_find_response(find_json).expect("valid TMDB find JSON");
    assert_eq!(tmdb_id, Some(693134));

    let details_json = r#"{
        "title": "Duna: Parte Dos",
        "overview": "Paul Atreides se une a Chani y a los Fremen en Arrakis.",
        "runtime": 166,
        "poster_path": "/poster_es.jpg",
        "backdrop_path": "/backdrop_hd.jpg",
        "images": {
            "logos": [
                { "file_path": "/logo_en.png", "iso_639_1": "en" },
                { "file_path": "/logo_es.png", "iso_639_1": "es" }
            ]
        }
    }"#;

    let mut movie = Movie {
        id: "yts-42001".to_string(),
        imdb_code: "tt15239678".to_string(),
        title: "Dune: Part Two".to_string(),
        year: 2024,
        rating: 8.6,
        runtime_mins: 0,
        director: String::new(),
        genres: Vec::new(),
        synopsis: String::new(),
        accent_rgb: [0, 0, 0],
        primary_rgb: [0, 0, 0],
        poster_url: None,
        backdrop_url: None,
        logo_url: None,
        sources: Vec::new(),
    };

    apply_movie_details(&mut movie, details_json).expect("valid TMDB details JSON");
    assert_eq!(movie.title, "Duna: Parte Dos");
    assert_eq!(movie.runtime_mins, 166);
    assert!(movie.synopsis.contains("Fremen"));
    assert_eq!(
        movie.poster_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/poster_es.jpg")
    );
    assert_eq!(
        movie.backdrop_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w1280/backdrop_hd.jpg")
    );
    assert_eq!(
        movie.logo_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/logo_es.png")
    );
}

#[test]
fn tmdb_parses_trending_and_discover_movie_list() {
    let payload = r#"{
        "page": 1,
        "results": [
            {
                "id": 693134,
                "title": "Duna: Parte Dos",
                "overview": "Paul Atreides se une a los Fremen.",
                "release_date": "2024-02-27",
                "vote_average": 8.4,
                "genre_ids": [878, 12, 28, 99999],
                "poster_path": "/duna_poster.jpg",
                "backdrop_path": "/duna_backdrop.jpg"
            },
            {
                "id": 27205,
                "title": "El Origen",
                "overview": "Un ladrón que roba secretos corporativos.",
                "release_date": "2010-07-15",
                "vote_average": 8.8,
                "genre_ids": [28, 878, 53],
                "poster_path": null,
                "backdrop_path": ""
            }
        ]
    }"#;

    let movies = parse_movie_list(payload).expect("valid TMDB list JSON");
    assert_eq!(movies.len(), 2);

    let first = &movies[0];
    assert_eq!(first.id, "693134");
    assert_eq!(first.title, "Duna: Parte Dos");
    assert_eq!(first.year, 2024);
    assert!((first.rating - 8.4).abs() < 0.01);
    assert_eq!(first.genres, vec!["Ciencia Ficción", "Aventura", "Acción"]);
    assert_eq!(
        first.poster_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/duna_poster.jpg")
    );
    assert_eq!(
        first.backdrop_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w1280/duna_backdrop.jpg")
    );

    let second = &movies[1];
    assert_eq!(second.id, "27205");
    assert_eq!(second.year, 2010);
    assert_eq!(second.poster_url, None);
    assert_eq!(second.backdrop_url, None);
}

#[test]
fn tmdb_filters_and_sorts_search_results() {
    let payload = r#"{
        "results": [
            {
                "id": 1,
                "title": "Zeta",
                "overview": "",
                "release_date": "2020-01-01",
                "vote_average": 7.5,
                "genre_ids": [18]
            },
            {
                "id": 2,
                "title": "Alfa",
                "overview": "",
                "release_date": "2024-05-10",
                "vote_average": 9.1,
                "genre_ids": [18, 878]
            },
            {
                "id": 3,
                "title": "Beta",
                "overview": "",
                "release_date": "2022-03-03",
                "vote_average": 8.0,
                "genre_ids": [35]
            }
        ]
    }"#;

    let movies = parse_movie_list(payload).expect("valid TMDB search list");
    let filter = SearchFilter {
        query: "a".to_string(),
        genre: Some("Drama".to_string()),
        quality: None,
        year: None,
        sort: SortOrder::Title,
    };

    let filtered = filter_and_sort_movies(movies, &filter);
    assert_eq!(filtered.len(), 2);
    assert_eq!(filtered[0].title, "Alfa");
    assert_eq!(filtered[1].title, "Zeta");
    assert_eq!(genre_name_to_id("Ciencia Ficción"), Some(878));
    assert_eq!(genre_id_to_name(53), Some("Thriller"));
    assert_eq!(map_discover_sort(SortOrder::Seeds), "popularity.desc");
    assert_eq!(map_discover_sort(SortOrder::Rating), "vote_average.desc");
    assert_eq!(map_discover_sort(SortOrder::Year), "primary_release_date.desc");
    assert_eq!(map_discover_sort(SortOrder::Title), "original_title.asc");
}

#[test]
fn tmdb_parses_movie_details_with_credits_and_external_ids() {
    let payload = r#"{
        "id": 693134,
        "title": "Duna: Parte Dos",
        "overview": "Paul Atreides busca venganza contra los conspiradores.",
        "release_date": "2024-02-27",
        "vote_average": 8.4,
        "runtime": 166,
        "poster_path": "/poster500.jpg",
        "backdrop_path": "/backdrop1280.jpg",
        "genres": [
            { "id": 878, "name": "Ciencia ficción" },
            { "id": 12, "name": "Aventura" }
        ],
        "external_ids": {
            "imdb_id": "tt15239678"
        },
        "credits": {
            "crew": [
                { "job": "Producer", "name": "Mary Parent" },
                { "job": "Director", "name": "Denis Villeneuve" }
            ]
        }
    }"#;

    let movie = parse_movie_details(payload).expect("valid TMDB movie details");
    assert_eq!(movie.id, "693134");
    assert_eq!(movie.imdb_code, "tt15239678");
    assert_eq!(movie.runtime_mins, 166);
    assert_eq!(movie.director, "Denis Villeneuve");
    assert_eq!(movie.genres, vec!["Ciencia ficción", "Aventura"]);
    assert_eq!(
        movie.poster_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/poster500.jpg")
    );
    assert_eq!(
        movie.backdrop_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w1280/backdrop1280.jpg")
    );
}

#[test]
fn tmdb_all_19_spanish_genres_roundtrip() {
    let expected: &[(u32, &str)] = &[
        (28, "Acción"),
        (16, "Animación"),
        (12, "Aventura"),
        (10752, "Bélica"),
        (878, "Ciencia Ficción"),
        (35, "Comedia"),
        (80, "Crimen"),
        (99, "Documental"),
        (18, "Drama"),
        (10751, "Familia"),
        (14, "Fantasía"),
        (36, "Historia"),
        (9648, "Misterio"),
        (10402, "Música"),
        (10770, "Película de TV"),
        (10749, "Romance"),
        (27, "Terror"),
        (53, "Thriller"),
        (37, "Western"),
    ];

    assert_eq!(TMDB_GENRES.len(), 19);
    let expected_names: Vec<&str> = expected.iter().map(|(_, name)| *name).collect();
    assert_eq!(TMDB_GENRES, expected_names.as_slice());

    for &(id, name) in expected {
        assert_eq!(genre_name_to_id(name), Some(id), "name -> id failed for {name}");
        assert_eq!(genre_id_to_name(id), Some(name), "id -> name failed for {id}");
    }

    assert_eq!(genre_name_to_id("pelicula de tv"), Some(10770));
    assert_eq!(genre_name_to_id("belica"), Some(10752));
    assert_eq!(genre_name_to_id("musica"), Some(10402));
    assert_eq!(genre_name_to_id("Suspenso"), Some(53));
    assert_eq!(genre_id_to_name(99999), None);
}

#[test]
fn yts_parse_sources_for_imdb_sorts_by_quality_and_seeds() {
    let payload = r#"{
        "status": "ok",
        "data": {
            "movie_count": 1,
            "movies": [
                {
                    "id": 42001,
                    "imdb_code": "tt15239678",
                    "title": "Dune: Part Two",
                    "torrents": [
                        {
                            "hash": "HASH_720",
                            "quality": "720p",
                            "type": "web",
                            "seeds": 900,
                            "peers": 120,
                            "size": "1.10 GB"
                        },
                        {
                            "hash": "HASH_1080_LOW",
                            "quality": "1080p",
                            "type": "web",
                            "seeds": 300,
                            "peers": 40,
                            "size": "2.20 GB"
                        },
                        {
                            "hash": "HASH_2160",
                            "quality": "2160p",
                            "type": "bluray",
                            "seeds": 500,
                            "peers": 80,
                            "size": "6.50 GB"
                        },
                        {
                            "hash": "HASH_1080_HIGH",
                            "quality": "1080p",
                            "type": "bluray",
                            "seeds": 1420,
                            "peers": 310,
                            "size": "2.65 GB"
                        }
                    ]
                }
            ]
        }
    }"#;

    let sources = parse_sources_for_imdb(payload, "tt15239678").expect("valid YTS sources");
    let hashes: Vec<&str> = sources.iter().map(|s| s.info_hash.as_str()).collect();
    assert_eq!(hashes, vec!["HASH_2160", "HASH_1080_HIGH", "HASH_1080_LOW", "HASH_720"]);

    let missing = parse_sources_for_imdb(payload, "tt0000000").expect("no match is empty");
    assert!(missing.is_empty());

    let empty_code = parse_sources_for_imdb(payload, "  ").expect("blank imdb is empty");
    assert!(empty_code.is_empty());

    let null_movies = r#"{"status": "ok", "data": {"movie_count": 0, "movies": null}}"#;
    let none_found = parse_sources_for_imdb(null_movies, "tt15239678").expect("null movies");
    assert!(none_found.is_empty());
}
