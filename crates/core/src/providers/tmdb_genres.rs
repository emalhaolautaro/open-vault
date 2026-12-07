pub const TMDB_GENRES: &[&str] = &[
    "Acción",
    "Animación",
    "Aventura",
    "Bélica",
    "Ciencia Ficción",
    "Comedia",
    "Crimen",
    "Documental",
    "Drama",
    "Familia",
    "Fantasía",
    "Historia",
    "Misterio",
    "Música",
    "Película de TV",
    "Romance",
    "Terror",
    "Thriller",
    "Western",
];

const TMDB_GENRE_MAP: &[(u32, &str)] = &[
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

pub fn genre_name_to_id(name: &str) -> Option<u32> {
    let target = normalize_genre(name);
    if target == "suspenso" {
        return Some(53);
    }
    TMDB_GENRE_MAP.iter().find(|(_, label)| normalize_genre(label) == target).map(|(id, _)| *id)
}

pub fn genre_id_to_name(id: u32) -> Option<&'static str> {
    TMDB_GENRE_MAP.iter().find(|(gid, _)| *gid == id).map(|(_, label)| *label)
}

use unicode_normalization::UnicodeNormalization;

pub(crate) fn normalize_genre(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .collect()
}
