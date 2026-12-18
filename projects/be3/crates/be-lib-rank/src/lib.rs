//! Ranking what a person typed against names, as a palette or a quick open lists what matches:
//! a substring score, and a fuzzy one that weighs a match in the title over one in the search
//! terms, and those over one in the detail. Pure, so a host's own quick open (be-host-blocks)
//! and beui's palettes rank the same way.

const EXACT: u32 = 100;
const PREFIX: u32 = 90;
const WORD_PREFIX: u32 = 75;
const CONTAINS: u32 = 50;
const SCATTERED: u32 = 30;
const TITLE_WEIGHT: u32 = 4;
const TERM_WEIGHT: u32 = 2;
const DETAIL_WEIGHT: u32 = 1;

/// The indices of `items` that `score` scores against `query`, the best first, ties in their
/// order.
pub fn rank<T>(items: &[T], query: &str, score: impl Fn(&T, &str) -> Option<u32>) -> Vec<usize> {
    let mut scored: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| Some((score(item, query)?, index)))
        .collect();
    scored.sort_by(|(a, first), (b, second)| b.cmp(a).then(first.cmp(second)));
    scored.into_iter().map(|(_, index)| index).collect()
}

/// Whether every word of `query` is in `text`, ignoring case: 0 if so.
pub fn substring_score(text: &str, query: &str) -> Option<u32> {
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
        .then_some(0)
}

/// How well `query` matches an item titled `title`, with search `terms` and a `detail`: each
/// word of it scored where it matches best, weighted by where, none if a word matches nowhere.
pub fn fuzzy_score(title: &str, terms: &[String], detail: &str, query: &str) -> Option<u32> {
    let query = query.trim().to_lowercase();
    let mut total = match word_score(title, &query, false) {
        Some(whole) if query.contains(' ') => whole * TITLE_WEIGHT,
        _ => 0,
    };
    for word in query.split_whitespace() {
        let title = word_score(title, word, true).map(|score| score * TITLE_WEIGHT);
        let terms = terms
            .iter()
            .filter_map(|term| word_score(term, word, false))
            .max()
            .map(|score| score * TERM_WEIGHT);
        let detail = word_score(detail, word, false).map(|score| score * DETAIL_WEIGHT);
        total += [title, terms, detail].into_iter().flatten().max()?;
    }
    Some(total)
}

fn word_score(field: &str, word: &str, scattered: bool) -> Option<u32> {
    let field = field.to_lowercase();
    if field == word {
        return Some(EXACT);
    }
    if field.starts_with(word) {
        return Some(PREFIX);
    }
    let starts_a_word = field.match_indices(word).any(|(at, _)| {
        field[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    });
    if starts_a_word {
        return Some(WORD_PREFIX);
    }
    if field.contains(word) {
        return Some(CONTAINS);
    }
    if !scattered {
        return None;
    }
    let mut wanted = word.chars().peekable();
    let (mut first, mut last) = (None, 0);
    for (at, letter) in field.chars().enumerate() {
        if wanted.peek() == Some(&letter) {
            wanted.next();
            first.get_or_insert(at);
            last = at;
        }
    }
    if wanted.peek().is_some() {
        return None;
    }
    let span = (last + 1 - first.unwrap_or(0)) as u32;
    let length = word.chars().count() as u32;
    Some(SCATTERED * length / span.max(length))
}

#[cfg(test)]
mod tests;
