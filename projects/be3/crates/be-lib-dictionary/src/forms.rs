//! What an English word may be a regular form of, by WordNet's own rules (its `morphy`).

use be_lib_ui_types::PartOfSpeech;

/// The endings of a part of speech, and what stands in their place in the word itself.
const ENDINGS: &[(PartOfSpeech, &str, &str)] = &[
    (PartOfSpeech::Noun, "'s", ""),
    (PartOfSpeech::Noun, "s'", "s"),
    (PartOfSpeech::Noun, "s", ""),
    (PartOfSpeech::Noun, "ses", "s"),
    (PartOfSpeech::Noun, "xes", "x"),
    (PartOfSpeech::Noun, "zes", "z"),
    (PartOfSpeech::Noun, "ches", "ch"),
    (PartOfSpeech::Noun, "shes", "sh"),
    (PartOfSpeech::Noun, "men", "man"),
    (PartOfSpeech::Noun, "ies", "y"),
    (PartOfSpeech::Verb, "s", ""),
    (PartOfSpeech::Verb, "ies", "y"),
    (PartOfSpeech::Verb, "es", "e"),
    (PartOfSpeech::Verb, "es", ""),
    (PartOfSpeech::Verb, "ed", "e"),
    (PartOfSpeech::Verb, "ed", ""),
    (PartOfSpeech::Verb, "ing", "e"),
    (PartOfSpeech::Verb, "ing", ""),
    (PartOfSpeech::Adjective, "er", ""),
    (PartOfSpeech::Adjective, "est", ""),
    (PartOfSpeech::Adjective, "er", "e"),
    (PartOfSpeech::Adjective, "est", "e"),
];

/// What `text`, in lower case, may be a regular form of, and as which part of speech: most of them
/// are no words.
pub fn bases(text: &str) -> Vec<(String, PartOfSpeech)> {
    let bases = ENDINGS.iter().filter_map(|(part, ending, instead)| {
        let stem = text.strip_suffix(ending).filter(|stem| !stem.is_empty())?;
        Some((format!("{stem}{instead}"), *part))
    });
    bases.collect()
}

/// `text` as the dictionary spells it: without the signs around it, its parts one space apart and
/// its apostrophes straight.
pub fn tidy(text: &str) -> String {
    let straight = text.replace('\u{2019}', "'");
    let outside = |sign: char| !sign.is_alphanumeric() && sign != '\'';
    let parts = straight.trim_matches(outside).split_whitespace();
    parts.collect::<Vec<_>>().join(" ")
}
