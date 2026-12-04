use std::collections::BTreeSet;

use crate::mock::movies::seed_movies;
use crate::models::{Movie, SearchFilter, SortOrder};
use crate::ports::CatalogProvider;

pub struct MockCatalogProvider {
    movies: Vec<Movie>,
}

impl Default for MockCatalogProvider {
    fn default() -> Self {
        Self {
            movies: seed_movies(),
        }
    }
}

impl CatalogProvider for MockCatalogProvider {
    fn featured(&self) -> Option<Movie> {
        self.movies.first().cloned()
    }

    fn trending(&self) -> Vec<Movie> {
        self.movies.clone()
    }

    fn genres(&self) -> Vec<String> {
        let unique: BTreeSet<String> = self
            .movies
            .iter()
            .flat_map(|m| m.genres.iter().cloned())
            .collect();
        unique.into_iter().collect()
    }

    fn search(&self, filter: &SearchFilter) -> Vec<Movie> {
        let query = filter.query.trim().to_lowercase();
        let genre = filter.genre.as_deref().map(str::to_lowercase);
        let quality = filter.quality.as_deref().map(str::to_lowercase);

        let mut results: Vec<Movie> = self
            .movies
            .iter()
            .filter(|m| {
                let matches_query = query.is_empty()
                    || m.title.to_lowercase().contains(&query)
                    || m.director.to_lowercase().contains(&query)
                    || m.synopsis.to_lowercase().contains(&query)
                    || m.year.to_string().contains(&query)
                    || m.genres.iter().any(|g| g.to_lowercase().contains(&query));

                let matches_genre = genre
                    .as_ref()
                    .is_none_or(|g| m.genres.iter().any(|mg| mg.to_lowercase() == *g));

                let matches_quality = quality.as_ref().is_none_or(|q| {
                    m.sources
                        .iter()
                        .any(|s| s.quality.to_lowercase().contains(q))
                });

                let matches_year = filter.year.is_none_or(|y| m.year == y);

                matches_query && matches_genre && matches_quality && matches_year
            })
            .cloned()
            .collect();

        match filter.sort {
            SortOrder::Seeds => results.sort_by_key(|m| std::cmp::Reverse(m.max_seeds())),
            SortOrder::Rating => results.sort_by(|a, b| b.rating.total_cmp(&a.rating)),
            SortOrder::Year => results.sort_by_key(|m| std::cmp::Reverse(m.year)),
            SortOrder::Title => results.sort_by_key(|m| m.title.to_lowercase()),
        }

        results
    }

    fn get_by_id(&self, id: &str) -> Option<Movie> {
        self.movies.iter().find(|m| m.id == id).cloned()
    }
}
