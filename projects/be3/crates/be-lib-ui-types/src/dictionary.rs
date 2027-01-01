//! What a dictionary says of a text: what a root answers its apps, and beui shows.

use be_wasm_schema::Schema;

/// Every word the text is, or is a form of; none where the dictionary has nothing of it.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Definitions {
    pub entries: Vec<Definition>,
    /// Who made the dictionary, to be shown with what it says.
    pub credit: String,
}

/// What a word means as one part of speech.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Definition {
    pub word: String,
    pub part: PartOfSpeech,
    pub meanings: Vec<Meaning>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Adjective,
    Adverb,
}

impl PartOfSpeech {
    pub fn name(self) -> &'static str {
        match self {
            Self::Noun => "noun",
            Self::Verb => "verb",
            Self::Adjective => "adjective",
            Self::Adverb => "adverb",
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Meaning {
    pub text: String,
    /// Sentences, or parts of some, that use the word so.
    pub examples: Vec<String>,
}
