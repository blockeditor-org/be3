//! Splitting text into terms: be-lib-graphemes' words, NFKC normalized and
//! case folded. Until be-lib-graphemes has UAX #29 words, a run of CJK or
//! Thai is one word, found only by its start (a prefix) or whole.

use unicode_normalization::UnicodeNormalization;

use std::collections::{BTreeMap, HashMap};

use crate::{BODY, NAME, Parts, Rests, Text};

/// A longer word is split into terms of at most this many bytes.
const LONGEST_TERM: usize = 64;

/// The folded form of a word, as terms are kept.
pub fn fold(word: &str) -> String {
    if word.is_ascii() {
        return word.to_ascii_lowercase();
    }
    let folded = caseless::default_case_fold_str(&word.nfkc().collect::<String>());
    folded.nfc().collect()
}

/// The terms of `text` in order, folded.
pub fn terms(text: &str) -> impl Iterator<Item = String> + '_ {
    be_lib_graphemes::words(text.as_bytes()).flat_map(|range| split(fold(&text[range])))
}

/// A term cut into pieces of at most `LONGEST_TERM` bytes on character
/// boundaries.
pub(crate) fn split(term: String) -> Vec<String> {
    if term.len() <= LONGEST_TERM {
        return vec![term];
    }
    let mut pieces = Vec::new();
    let mut rest = term.as_str();
    while !rest.is_empty() {
        let mut end = rest.len().min(LONGEST_TERM);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        pieces.push(rest[..end].to_owned());
        rest = &rest[end..];
    }
    pieces
}

/// A term as the dictionary keys it: its field's byte, then the term.
pub(crate) fn key(field: u8, term: &str) -> Vec<u8> {
    let mut key = Vec::with_capacity(term.len() + 1);
    key.push(field);
    key.extend_from_slice(term.as_bytes());
    key
}

/// The keys of a document's terms, each with its positions, and each field's length in terms.
/// Each word the text holds is folded once, however often it stands there.
pub(crate) async fn document_terms(
    parts: &impl Parts,
    text: &Text,
) -> (BTreeMap<Vec<u8>, Vec<u32>>, [u32; 2]) {
    let mut out = BTreeMap::new();
    let mut lengths = [0; 2];
    let mut rests = Rests::default();
    for (field, text) in [(NAME, &text.name), (BODY, &text.body)] {
        // The terms found so far with their positions, where each of them is there, and which
        // of them each word is: a long word is several, and words may fold to the same.
        let mut found: Vec<Vec<u32>> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut words: HashMap<&str, Vec<usize>> = HashMap::new();
        let length = &mut lengths[field as usize];
        for range in be_lib_graphemes::words(text.as_bytes()) {
            let word = &text[range];
            let terms = words.entry(word).or_insert_with(|| {
                split(fold(word))
                    .into_iter()
                    .map(|term| {
                        *places.entry(term).or_insert_with(|| {
                            found.push(Vec::new());
                            found.len() - 1
                        })
                    })
                    .collect()
            });
            for &term in terms.iter() {
                found[term].push(*length);
                *length += 1;
            }
            rests.went_over_one(parts).await;
        }
        for (term, place) in places {
            out.insert(key(field, &term), std::mem::take(&mut found[place]));
        }
    }
    (out, lengths)
}
