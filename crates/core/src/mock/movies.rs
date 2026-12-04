use crate::models::{Movie, TorrentSource};

fn src(q: &str, t: &str, size: &str, seeds: u32, peers: u32, hash: &str) -> TorrentSource {
    TorrentSource {
        quality: q.to_string(),
        torrent_type: t.to_string(),
        size: size.to_string(),
        seeds,
        peers,
        info_hash: hash.to_string(),
    }
}

fn std_sources(tag: &str, s4k: u32, s1080: u32, s720: u32) -> Vec<TorrentSource> {
    vec![
        src("2160p 4K", "BluRay", "14.2 GB", s4k, s4k / 4, &format!("{tag}4k00a1b2")),
        src("1080p", "BluRay", "2.6 GB", s1080, s1080 / 3, &format!("{tag}1080c3d4")),
        src("720p", "WebRip", "1.1 GB", s720, s720 / 3, &format!("{tag}720e5f6")),
    ]
}

#[allow(clippy::too_many_arguments)]
fn mk_movie(
    id: &str,
    imdb: &str,
    title: &str,
    year: u16,
    rating: f32,
    runtime: u16,
    director: &str,
    genres: &[&str],
    synopsis: &str,
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    sources: Vec<TorrentSource>,
) -> Movie {
    Movie {
        id: id.to_string(),
        imdb_code: imdb.to_string(),
        title: title.to_string(),
        year,
        rating,
        runtime_mins: runtime,
        director: director.to_string(),
        genres: genres.iter().map(|g| (*g).to_string()).collect(),
        synopsis: synopsis.to_string(),
        accent_rgb,
        primary_rgb,
        poster_url: None,
        backdrop_url: None,
        logo_url: None,
        sources,
    }
}

pub(super) fn seed_movies() -> Vec<Movie> {
    vec![
        mk_movie(
            "dune-2", "tt15239678", "Dune: Parte Dos", 2024, 8.6, 166, "Denis Villeneuve",
            &["Ciencia Ficción", "Aventura", "Drama"],
            "Paul Atreides se une a Chani y a los Fremen mientras busca venganza contra los conspiradores que destruyeron a su familia en Arrakis.",
            [184, 118, 54], [245, 198, 112], std_sources("dune2", 1840, 3290, 940),
        ),
        mk_movie(
            "blade-runner-2049", "tt1856101", "Blade Runner 2049", 2017, 8.0, 164, "Denis Villeneuve",
            &["Ciencia Ficción", "Neo-Noir", "Thriller"],
            "El oficial K descubre un secreto enterrado desde hace décadas que podría sumir en el caos los restos de la sociedad humana.",
            [26, 78, 96], [255, 118, 64], std_sources("br2049", 1120, 2410, 780),
        ),
        mk_movie(
            "interstellar", "tt0816692", "Interstellar", 2014, 8.7, 169, "Christopher Nolan",
            &["Ciencia Ficción", "Drama", "Aventura"],
            "Un equipo de exploradores viaja a través de un agujero de gusano en el espacio en un intento por asegurar la supervivencia de la humanidad.",
            [24, 34, 58], [218, 178, 112], std_sources("inter", 1620, 2950, 890),
        ),
        mk_movie(
            "arrival", "tt2543164", "La Llegada", 2016, 7.9, 116, "Denis Villeneuve",
            &["Ciencia Ficción", "Drama", "Misterio"],
            "Cuando doce misteriosas naves espaciales descienden sobre la Tierra, una lingüista lidera un equipo para descifrar su idioma antes de una guerra global.",
            [52, 64, 72], [186, 206, 214], std_sources("arriv", 640, 1480, 510),
        ),
        mk_movie(
            "the-batman", "tt1877830", "The Batman", 2022, 7.8, 176, "Matt Reeves",
            &["Crimen", "Neo-Noir", "Thriller"],
            "En su segundo año combatiendo el crimen en Gotham, Batman investiga una red de corrupción vinculada a su propia familia mientras persigue al Acertijo.",
            [74, 18, 22], [228, 52, 46], std_sources("bat22", 1310, 2680, 820),
        ),
        mk_movie(
            "oppenheimer", "tt15398776", "Oppenheimer", 2023, 8.3, 180, "Christopher Nolan",
            &["Drama", "Historia", "Thriller"],
            "La historia del físico teórico J. Robert Oppenheimer y su papel decisivo en el desarrollo de la primera bomba atómica durante el Proyecto Manhattan.",
            [92, 44, 24], [250, 148, 56], std_sources("oppen", 1710, 3120, 910),
        ),
        mk_movie(
            "parasite", "tt6751668", "Parásitos", 2019, 8.5, 132, "Bong Joon-ho",
            &["Thriller", "Drama", "Comedia Negra"],
            "La familia Kim, sin recursos pero ingeniosa, se infiltra poco a poco en la vida cotidiana de la adinerada familia Park con consecuencias imprevisibles.",
            [38, 62, 48], [188, 216, 132], std_sources("paras", 980, 2190, 740),
        ),
        mk_movie(
            "drive", "tt0780504", "Drive", 2011, 7.8, 100, "Nicolas Winding Refn",
            &["Crimen", "Neo-Noir", "Drama"],
            "Un silencioso doble de riesgo y conductor nocturno en Los Ángeles arriesga todo para proteger a su vecina y su hijo de un robo que sale mal.",
            [62, 22, 74], [248, 88, 168], std_sources("drive", 520, 1340, 490),
        ),
        mk_movie(
            "akira", "tt0094625", "Akira", 1988, 8.0, 124, "Katsuhiro Otomo",
            &["Animación", "Ciencia Ficción", "Cyberpunk"],
            "En Neo-Tokio en el año 2019, un proyecto militar secreto desata poderes telequinéticos incontrolables en un miembro de una banda de motociclistas.",
            [118, 20, 28], [246, 214, 72], std_sources("akira", 870, 1790, 610),
        ),
    ]
}
