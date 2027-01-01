//! What an English word may be a regular form of, by WordNet's own rules (its `morphy`).

use crate::Part;

/// The endings of a part of speech, and what stands in their place in the word itself.
const ENDINGS: &[(Part, &str, &str)] = &[
    (Part::Noun, "'s", ""),
    (Part::Noun, "s'", "s"),
    (Part::Noun, "s", ""),
    (Part::Noun, "ses", "s"),
    (Part::Noun, "xes", "x"),
    (Part::Noun, "zes", "z"),
    (Part::Noun, "ches", "ch"),
    (Part::Noun, "shes", "sh"),
    (Part::Noun, "men", "man"),
    (Part::Noun, "ies", "y"),
    (Part::Verb, "s", ""),
    (Part::Verb, "ies", "y"),
    (Part::Verb, "es", "e"),
    (Part::Verb, "es", ""),
    (Part::Verb, "ed", "e"),
    (Part::Verb, "ed", ""),
    (Part::Verb, "ing", "e"),
    (Part::Verb, "ing", ""),
    (Part::Adjective, "er", ""),
    (Part::Adjective, "est", ""),
    (Part::Adjective, "er", "e"),
    (Part::Adjective, "est", "e"),
];

/// What `text`, in lower case, may be a regular form of, and as which part of speech: most of them
/// are no words.
pub fn bases(text: &str) -> Vec<(String, Part)> {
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
