use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleEntry {
    pub id: String,
    pub language: String,
    pub download_url: String,
}

/// Parses YIFY/yts-subs HTML for `/subtitles/...` links, converts them to
/// `{base_url}/subtitle/....zip`, deduplicates by lowercase language, and
/// sorts Spanish first, then alphabetically.
pub fn parse_yify_html(html: &str, base_url: &str) -> Vec<SubtitleEntry> {
    let clean_base = base_url.trim_end_matches('/');
    let mut entries = Vec::new();
    let mut seen_langs = HashSet::new();
    let mut cursor = 0usize;
    let mut prev_end = 0usize;

    while let Some((href_pos, raw_slug, next_pos)) = find_next_subtitle_href(html, cursor) {
        cursor = next_pos;
        let slug = raw_slug
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/')
            .trim_end_matches(".zip");

        if slug.is_empty() || slug.bytes().any(|b| b.is_ascii_whitespace()) {
            prev_end = next_pos;
            continue;
        }

        let row_start = html[prev_end..href_pos]
            .rfind("<tr")
            .map(|offset| prev_end + offset)
            .unwrap_or(prev_end);
        let row_end = html[next_pos..]
            .find("</tr>")
            .map(|offset| next_pos + offset)
            .unwrap_or_else(|| html.len().min(next_pos + 512));

        let language = extract_sub_lang(&html[row_start..href_pos])
            .or_else(|| extract_sub_lang(&html[next_pos..row_end]))
            .or_else(|| infer_language_from_slug(slug))
            .unwrap_or_else(|| "Unknown".to_string());

        let lang_key = language.to_ascii_lowercase();
        if seen_langs.insert(lang_key) {
            entries.push(SubtitleEntry {
                id: slug.to_string(),
                language,
                download_url: format!("{clean_base}/subtitle/{slug}.zip"),
            });
        }
        prev_end = next_pos;
    }

    entries.sort_by(|a, b| {
        let a_low = a.language.to_ascii_lowercase();
        let b_low = b.language.to_ascii_lowercase();
        lang_priority(&a_low)
            .cmp(&lang_priority(&b_low))
            .then_with(|| a_low.cmp(&b_low))
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn find_next_subtitle_href(html: &str, from: usize) -> Option<(usize, &str, usize)> {
    let slice = html.get(from..)?;
    let dbl = slice.find("href=\"/subtitles/").map(|i| (i, '"', 17usize));
    let sgl = slice.find("href='/subtitles/").map(|i| (i, '\'', 17usize));
    let (rel_pos, quote, prefix_len) = match (dbl, sgl) {
        (Some(a), Some(b)) => {
            if a.0 <= b.0 {
                a
            } else {
                b
            }
        }
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    let abs_pos = from + rel_pos;
    let slug_start = abs_pos + prefix_len;
    let end_offset = html[slug_start..].find(quote)?;
    let slug = &html[slug_start..slug_start + end_offset];
    Some((abs_pos, slug, slug_start + end_offset + 1))
}

fn extract_sub_lang(fragment: &str) -> Option<String> {
    let idx = fragment.rfind("sub-lang")?;
    let after_tag = fragment[idx..].find('>')? + idx + 1;
    let close = fragment[after_tag..].find('<')? + after_tag;
    let text = fragment[after_tag..close].trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn infer_language_from_slug(slug: &str) -> Option<String> {
    let before_yify = slug.split("-yify-").next()?;
    let token = before_yify.rsplit('-').next()?.trim();
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut chars = token.chars();
    let first = chars.next()?.to_ascii_uppercase();
    Some(format!("{first}{}", chars.as_str().to_ascii_lowercase()))
}

fn lang_priority(lang_lower: &str) -> u8 {
    if lang_lower == "spanish" {
        0
    } else if lang_lower.starts_with("spanish") {
        1
    } else {
        2
    }
}
