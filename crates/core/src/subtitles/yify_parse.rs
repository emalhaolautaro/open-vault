use std::collections::HashMap;

use scraper::{ElementRef, Html, Selector};

use crate::subtitles::hash::score_release_format;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleEntry {
    pub id: String,
    pub language: String,
    pub download_url: String,
}

/// Parses YIFY/yts-subs HTML for `/subtitles/...` links, selecting the highest-rated
/// entry per lowercase language, sorting Spanish first, English second, then alphabetically.
pub fn parse_yify_html(html: &str, base_url: &str) -> Vec<SubtitleEntry> {
    parse_yify_html_for_format(html, base_url, None)
}

/// Parses YIFY/yts-subs HTML using `scraper`, scoring each row by `(format_score, rating)`
/// against `movie_format` and keeping the best entry for every available language.
pub fn parse_yify_html_for_format(
    html: &str,
    base_url: &str,
    movie_format: Option<&str>,
) -> Vec<SubtitleEntry> {
    let (Ok(link_sel), Ok(lang_sel), Ok(rating_sel)) = (
        Selector::parse(r#"a[href^="/subtitles/"]"#),
        Selector::parse(".sub-lang"),
        Selector::parse(".rating-cell"),
    ) else {
        return Vec::new();
    };

    let clean_base = base_url.trim_end_matches('/');
    let wrapped;
    let doc_input = if !html.to_ascii_lowercase().contains("<table") && html.contains("<tr") {
        wrapped = format!("<table>{html}</table>");
        wrapped.as_str()
    } else {
        html
    };
    let doc = Html::parse_document(doc_input);
    let mut best_by_lang: HashMap<String, ((i32, i32), SubtitleEntry)> = HashMap::new();

    for anchor in doc.select(&link_sel) {
        let Some(href) = anchor.attr("href") else { continue };
        let Some(raw_slug) = href.strip_prefix("/subtitles/") else { continue };
        let slug = raw_slug
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/')
            .trim_end_matches(".zip");
        if slug.is_empty() || slug.bytes().any(|b| b.is_ascii_whitespace()) {
            continue;
        }

        let row = enclosing_row(anchor);
        let language = row
            .and_then(|tr| extract_selector_text(tr, &lang_sel))
            .or_else(|| infer_language_from_slug(slug))
            .unwrap_or_else(|| "Unknown".to_string());
        let rating = row
            .and_then(|tr| extract_selector_text(tr, &rating_sel))
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        let release_text: String = anchor.text().collect();
        let score = (score_release_format(&release_text, movie_format), rating);

        let lang_key = language.to_ascii_lowercase();
        let entry = SubtitleEntry {
            id: slug.to_string(),
            language,
            download_url: build_zip_url(clean_base, slug),
        };
        if best_by_lang.get(&lang_key).is_none_or(|(prev, _)| score > *prev) {
            best_by_lang.insert(lang_key, (score, entry));
        }
    }

    let mut entries: Vec<SubtitleEntry> = best_by_lang.into_values().map(|(_, e)| e).collect();
    entries.sort_by(|a, b| {
        let (a_low, b_low) = (a.language.to_ascii_lowercase(), b.language.to_ascii_lowercase());
        lang_priority(&a_low)
            .cmp(&lang_priority(&b_low))
            .then_with(|| a_low.cmp(&b_low))
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn enclosing_row(el: ElementRef<'_>) -> Option<ElementRef<'_>> {
    el.ancestors().find_map(|node| {
        let elem = ElementRef::wrap(node)?;
        elem.value().name().eq_ignore_ascii_case("tr").then_some(elem)
    })
}

fn extract_selector_text(root: ElementRef<'_>, sel: &Selector) -> Option<String> {
    let text = root.select(sel).next()?.text().collect::<String>();
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn build_zip_url(clean_base: &str, slug: &str) -> String {
    if let Some(host) = clean_base.strip_prefix("https://")
        && host.to_ascii_lowercase().contains("yts-subs.")
    {
        return format!("https://subtitles.{host}/subtitles/{slug}.zip");
    }
    format!("{clean_base}/subtitle/{slug}.zip")
}

fn infer_language_from_slug(slug: &str) -> Option<String> {
    let token = slug.split("-yify-").next()?.rsplit('-').next()?.trim();
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut chars = token.chars();
    let first = chars.next()?.to_ascii_uppercase();
    Some(format!("{first}{}", chars.as_str().to_ascii_lowercase()))
}

fn lang_priority(lang_lower: &str) -> u8 {
    match lang_lower {
        "spanish" => 0,
        s if s.starts_with("spanish") => 1,
        "english" => 2,
        s if s.starts_with("english") => 3,
        _ => 4,
    }
}
