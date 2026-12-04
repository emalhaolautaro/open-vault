use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbFindResponse {
    #[serde(default)]
    pub(crate) movie_results: Vec<TmdbFindMovie>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbFindMovie {
    pub(crate) id: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbListResponse {
    #[serde(default)]
    pub(crate) results: Vec<TmdbListItem>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct TmdbListItem {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) overview: String,
    pub(crate) release_date: Option<String>,
    pub(crate) vote_average: f32,
    pub(crate) genre_ids: Vec<u32>,
    pub(crate) poster_path: Option<String>,
    pub(crate) backdrop_path: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct TmdbMovieDetails {
    pub(crate) id: u64,
    pub(crate) imdb_id: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) overview: Option<String>,
    pub(crate) release_date: Option<String>,
    pub(crate) vote_average: f32,
    pub(crate) runtime: Option<u16>,
    pub(crate) genres: Vec<TmdbGenre>,
    pub(crate) poster_path: Option<String>,
    pub(crate) backdrop_path: Option<String>,
    pub(crate) images: Option<TmdbImages>,
    pub(crate) credits: Option<TmdbCredits>,
    pub(crate) external_ids: Option<TmdbExternalIds>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbGenre {
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbCredits {
    #[serde(default)]
    pub(crate) crew: Vec<TmdbCrewMember>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbCrewMember {
    #[serde(default)]
    pub(crate) job: String,
    #[serde(default)]
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbExternalIds {
    pub(crate) imdb_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbImages {
    #[serde(default)]
    pub(crate) logos: Vec<TmdbImageAsset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TmdbImageAsset {
    #[serde(default)]
    pub(crate) file_path: String,
    pub(crate) iso_639_1: Option<String>,
}
