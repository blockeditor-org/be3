//! The English dictionary be3 comes with (projects/be3/decisions/the_dictionary_is_be3s_own.md):
//! its file, which be-tool-dictionary makes of Open English WordNet in the build, and looking a
//! text up in it.
//!
//! The file is an index of the words and, apart from them, what they mean, as many words share a
//! meaning. Each is in pieces packed by themselves, so a text is looked up by unpacking a few of
//! them.

mod forms;

use std::collections::BTreeMap;

use be_wasm_schema::Schema;

/// Who made what the dictionary says, which its licences ask to stand where it is shown.
pub const CREDIT: &str = "Open English WordNet 2025, CC BY 4.0. Based on WordNet, © Princeton University";

/// About how many bytes a piece has unpacked: more pack smaller, fewer are quicker to look in.
const PIECE: usize = 64 * 1024;
const LEVEL: i32 = 19;

#[derive(Schema)]
#[schema(unfrozen)]
struct File {
    words: Vec<Piece<String>>,
    meanings: Vec<Piece<u32>>,
}

/// Some of the words or meanings, in order, packed.
#[derive(Schema)]
#[schema(unfrozen)]
struct Piece<K> {
    /// The first of them, a word or a meaning's number.
    first: K,
    packed: Vec<u8>,
}

/// What the dictionary has under one text, spelled as it is there.
#[derive(Clone, Debug, Default, Schema)]
#[schema(unfrozen)]
pub struct Word {
    pub senses: Vec<Senses>,
    /// The words it is an irregular form of: "go" of "went".
    pub form_of: Vec<String>,
}

/// What a word means as one part of speech, each by its number among the meanings.
#[derive(Clone, Debug, Schema)]
#[schema(unfrozen)]
pub struct Senses {
    pub part: Part,
    pub meanings: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen, closed)]
pub enum Part {
    Noun,
    Verb,
    Adjective,
    Adverb,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Self::Noun => "noun",
            Self::Verb => "verb",
            Self::Adjective => "adjective",
            Self::Adverb => "adverb",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct Meaning {
    pub text: String,
    pub examples: Vec<String>,
}

/// A word a text is, or is a form of, as one part of speech.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    pub part: Part,
    pub meanings: Vec<Meaning>,
}

/// The dictionary's file, of its words and the meanings their numbers name.
pub fn pack(words: BTreeMap<String, Word>, meanings: Vec<Meaning>) -> Vec<u8> {
    encoded(&File {
        words: pieces(words, |(word, _)| word.clone()),
        meanings: pieces((0..).zip(meanings), |(number, _)| *number),
    })
}

fn encoded<T: be_wasm_schema::Encode>(value: &T) -> Vec<u8> {
    be_wasm_schema::encode(value).expect("words and numbers are encoded without fail")
}

fn pieces<K, T: be_wasm_schema::Encode>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> Vec<Piece<K>> {
    let mut pieces = Vec::new();
    let (mut held, mut size) = (Vec::new(), 0);
    let mut close = |held: &mut Vec<T>| {
        if let Some(first) = held.first() {
            let packed = zstd::encode_all(&*encoded(held), LEVEL);
            pieces.push(Piece {
                first: key(first),
                packed: packed.expect("memory is written to without fail"),
            });
            held.clear();
        }
    };
    for item in items {
        size += encoded(&item).len();
        held.push(item);
        if size >= PIECE {
            close(&mut held);
            size = 0;
        }
    }
    close(&mut held);
    pieces
}

/// What of `pieces` the one that would hold `key` has.
fn unpack<K: PartialOrd<Q>, Q: ?Sized, T: for<'a> be_wasm_schema::Decode<'a>>(
    pieces: &[Piece<K>],
    key: &Q,
) -> Result<Vec<T>, String> {
    let after = pieces.partition_point(|piece| piece.first <= *key);
    let Some(piece) = after.checked_sub(1).map(|at| &pieces[at]) else {
        return Ok(Vec::new());
    };
    let bytes = zstd::decode_all(&*piece.packed).map_err(damaged)?;
    be_wasm_schema::decode(&bytes).map_err(damaged)
}

fn damaged(error: impl std::fmt::Display) -> String {
    format!("the dictionary is damaged: {error}")
}

pub struct Dictionary(File);

impl Dictionary {
    pub fn read(file: &[u8]) -> Result<Self, String> {
        be_wasm_schema::decode(file).map(Self).map_err(damaged)
    }

    /// What `text`, a word or several that are one ("give up"), means: as it is written, in lower
    /// case, and as the irregular or regular form it may be of other words. Nothing where the
    /// dictionary has none of them.
    pub fn look_up(&self, text: &str) -> Result<Vec<Entry>, String> {
        let text = forms::tidy(text);
        let lower = text.to_lowercase();
        let mut entries = Vec::new();
        for text in [Some(&text), Some(&lower).filter(|lower| **lower != text)]
            .into_iter()
            .flatten()
        {
            self.add(text, None, &mut entries)?;
            for base in self.word(text)?.map_or(Vec::new(), |word| word.form_of) {
                self.add(&base, None, &mut entries)?;
            }
        }
        for (base, part) in forms::bases(&lower) {
            self.add(&base, Some(part), &mut entries)?;
        }
        // "gave up" and "gives up" are forms of their first word.
        if let Some((first, rest)) = lower.split_once(' ') {
            let irregular = self.word(first)?.map_or(Vec::new(), |word| word.form_of);
            let regular = forms::bases(first).into_iter().map(|(base, _)| base);
            for base in irregular.into_iter().chain(regular) {
                self.add(&format!("{base} {rest}"), Some(Part::Verb), &mut entries)?;
            }
        }
        Ok(entries)
    }

    /// Adds what `word` itself means, as `part` alone if that is given, to `entries` that lack it.
    fn add(&self, word: &str, part: Option<Part>, entries: &mut Vec<Entry>) -> Result<(), String> {
        let senses = self.word(word)?.map_or(Vec::new(), |word| word.senses);
        for senses in senses {
            let known = |entry: &Entry| entry.word == word && entry.part == senses.part;
            if part.is_some_and(|part| part != senses.part) || entries.iter().any(known) {
                continue;
            }
            let meanings = senses.meanings.iter().map(|number| self.meaning(*number));
            entries.push(Entry {
                word: word.to_owned(),
                part: senses.part,
                meanings: meanings.collect::<Result<_, _>>()?,
            });
        }
        Ok(())
    }

    fn word(&self, text: &str) -> Result<Option<Word>, String> {
        let words: Vec<(String, Word)> = unpack(&self.0.words, text)?;
        Ok(words
            .into_iter()
            .find_map(|(word, held)| (word == text).then_some(held)))
    }

    fn meaning(&self, number: u32) -> Result<Meaning, String> {
        let meanings: Vec<(u32, Meaning)> = unpack(&self.0.meanings, &number)?;
        let found = meanings.into_iter().find(|(held, _)| *held == number);
        Ok(found.ok_or_else(|| damaged("a meaning is missing"))?.1)
    }
}

#[cfg(test)]
mod tests;
