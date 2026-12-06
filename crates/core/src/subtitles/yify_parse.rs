use std::collections::HashMap;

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

/// Parses YIFY/yts-subs HTML, scoring each row by `(format_score, rating)` against
/// `movie_format` and keeping the best entry for every available language.
pub fn parse_yify_html_for_format(
    html: &str,
    base_url: &str,
    movie_format: Option<&str>,
) -> Vec<SubtitleEntry> {
    let clean_base = base_url.trim_end_matches('/');
    let mut best_by_lang: HashMap<String, ((i32, i32), SubtitleEntry)> = HashMap::new();
    let (mut cursor, mut prev_end) = (0usize, 0usize);

    while let Some((href_pos, raw_slug, next_pos)) = find_next_subtitle_href(html, cursor) {
        cursor = next_pos;
        let slug = raw_slug
            .split(['?', '#']).next().unwrap_or("")
            .trim_end_matches('/').trim_end_matches(".zip");
        if slug.is_empty() || slug.bytes().any(|b| b.is_ascii_whitespace()) {
            prev_end = next_pos;
            continue;
        }
        let row_start = html[prev_end..href_pos].rfind("<tr").map(|o| prev_end + o).unwrap_or(prev_end);
        let row_end = html[next_pos..].find("</tr>").map(|o| next_pos + o)
            .unwrap_or_else(|| html.len().min(next_pos + 512));

        let language = extract_sub_lang(&html[row_start..href_pos])
            .or_else(|| extract_sub_lang(&html[next_pos..row_end]))
            .or_else(|| infer_language_from_slug(slug))
            .unwrap_or_else(|| "Unknown".to_string());
        let rating = extract_rating(&html[row_start..row_end]).unwrap_or(0);
        let release_text = extract_anchor_text(&html[next_pos..row_end]);
        let score = (score_format(&release_text, movie_format), rating);

        let lang_key = language.to_ascii_lowercase();
        let entry = SubtitleEntry {
            id: slug.to_string(),
            language,
            download_url: build_zip_url(clean_base, slug),
        };
        if best_by_lang.get(&lang_key).is_none_or(|(prev, _)| score > *prev) {
            best_by_lang.insert(lang_key, (score, entry));
        }
        prev_end = next_pos;
    }

    let mut entries: Vec<SubtitleEntry> = best_by_lang.into_values().map(|(_, e)| e).collect();
    entries.sort_by(|a, b| {
        let (a_low, b_low) = (a.language.to_ascii_lowercase(), b.language.to_ascii_lowercase());
        lang_priority(&a_low).cmp(&lang_priority(&b_low))
            .then_with(|| a_low.cmp(&b_low))
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

fn build_zip_url(clean_base: &str, slug: &str) -> String {
    if let Some(host) = clean_base.strip_prefix("https://")
        && host.to_ascii_lowercase().contains("yts-subs.")
    {
        return format!("https://subtitles.{host}/subtitles/{slug}.zip");
    }
    format!("{clean_base}/subtitle/{slug}.zip")
}

fn extract_rating(row_html: &str) -> Option<i32> {
    let cell = row_html.find("rating-cell")?;
    let after_cell = &row_html[cell..];
    let span = after_cell.find("<span")?;
    let after_tag = after_cell[span..].find('>')? + span + 1;
    let close = after_cell[after_tag..].find('<')? + after_tag;
    after_cell[after_tag..close].trim().parse::<i32>().ok()
}

fn extract_anchor_text(fragment: &str) -> String {
    let Some(gt) = fragment.find('>') else { return String::new(); };
    let inner = &fragment[gt + 1..];
    let end = inner.find("</a>").or_else(|| inner.find("</A>")).unwrap_or(inner.len());
    let (mut out, mut in_tag) = (String::with_capacity(end), false);
    for ch in inner[..end].chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn score_format(row_text: &str, movie_format: Option<&str>) -> i32 {
    let Some(fmt) = movie_format.map(str::trim).filter(|s| !s.is_empty()) else { return 0; };
    let (row_low, fmt_low) = (row_text.to_ascii_lowercase(), fmt.to_ascii_lowercase());
    let mut score = 0i32;
    if source_class(&fmt_low).is_some() && source_class(&fmt_low) == source_class(&row_low) {
        score += 4;
    }
    if resolution(&fmt_low).is_some() && resolution(&fmt_low) == resolution(&row_low) {
        score += 3;
    }
    if row_low.contains("yify") || row_low.contains("yts") {
        score += 2;
    }
    if is_bad_release(&row_low) && !is_bad_release(&fmt_low) {
        score -= 10;
    }
    score
}

fn source_class(s: &str) -> Option<u8> {
    if s.contains("bluray") || s.contains("blu-ray") || s.contains("brrip") || s.contains("bdrip") {
        Some(1)
    } else if s.contains("web-dl") || s.contains("webrip") || has_token(s, "web") {
        Some(2)
    } else if s.contains("dvdrip") {
        Some(3)
    } else {
        None
    }
}

fn resolution(s: &str) -> Option<u16> {
    if s.contains("2160p") || has_token(s, "4k") { Some(2160) }
    else if s.contains("1080p") { Some(1080) }
    else if s.contains("720p") { Some(720) }
    else { None }
}

fn is_bad_release(s: &str) -> bool {
    s.contains("telesync") || s.contains("dvdscr") || s.contains("hdcam")
        || s.contains("camrip") || s.contains("prologue")
        || has_token(s, "cam") || has_token(s, "cd1") || has_token(s, "cd2")
}

fn has_token(s: &str, tok: &str) -> bool {
    s.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| t == tok)
}

fn find_next_subtitle_href(html: &str, from: usize) -> Option<(usize, &str, usize)> {
    let slice = html.get(from..)?;
    let dbl = slice.find("href=\"/subtitles/").map(|i| (i, '"', 17usize));
    let sgl = slice.find("href='/subtitles/").map(|i| (i, '\'', 17usize));
    let (rel_pos, quote, prefix_len) = match (dbl, sgl) {
        (Some(a), Some(b)) => if a.0 <= b.0 { a } else { b },
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    let abs_pos = from + rel_pos;
    let slug_start = abs_pos + prefix_len;
    let end_offset = html[slug_start..].find(quote)?;
    Some((abs_pos, &html[slug_start..slug_start + end_offset], slug_start + end_offset + 1))
}

fn extract_sub_lang(fragment: &str) -> Option<String> {
    let idx = fragment.rfind("sub-lang")?;
    let after_tag = fragment[idx..].find('>')? + idx + 1;
    let close = fragment[after_tag..].find('<')? + after_tag;
    let text = fragment[after_tag..close].trim();
    (!text.is_empty()).then(|| text.to_string())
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
