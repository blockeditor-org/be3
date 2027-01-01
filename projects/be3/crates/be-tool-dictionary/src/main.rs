//! Makes the dictionary be3 comes with: `be-tool-dictionary DIR OUT`, where DIR holds the JSON
//! files of Open English WordNet's release, `entries-*.json` with its words and the others, but
//! `frames.json`, with what they mean.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::path::Path;

use be_lib_dictionary::{Senses, Word};
use be_lib_ui_types::{Meaning, PartOfSpeech};
use serde::Deserialize;

/// How many of a meaning's examples are kept.
const EXAMPLES: usize = 2;

/// What a word is as one part of speech.
#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    form: Vec<String>,
    sense: Vec<Sense>,
}

#[derive(Deserialize)]
struct Sense {
    synset: String,
}

#[derive(Deserialize)]
struct Synset {
    definition: Vec<String>,
    #[serde(default)]
    example: Vec<Example>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Example {
    Ours(String),
    Quoted { text: String },
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = &arguments[..] else {
        return Err("usage: be-tool-dictionary DIR OUT".into());
    };
    std::fs::write(to, made_of(Path::new(from))?)?;
    Ok(())
}

fn made_of(directory: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut files = Vec::new();
    for file in std::fs::read_dir(directory)? {
        files.push(file?.path());
    }
    files.sort();
    let (mut numbers, mut meanings) = (HashMap::new(), Vec::new());
    let mut listed = BTreeMap::<String, BTreeMap<String, Listed>>::new();
    for file in &files {
        let name = file.file_name().and_then(|name| name.to_str());
        let name = name.ok_or("a file's name is no text")?;
        let text = std::fs::read(file)?;
        if name.starts_with("entries-") {
            let words: BTreeMap<String, _> = serde_json::from_slice(&text)?;
            listed.extend(words);
        } else if name != "frames.json" {
            let synsets: BTreeMap<String, Synset> = serde_json::from_slice(&text)?;
            for (id, synset) in synsets {
                numbers.insert(id, u32::try_from(meanings.len())?);
                let examples = synset.example.into_iter().take(EXAMPLES);
                meanings.push(Meaning {
                    text: synset.definition.join("; "),
                    examples: examples
                        .map(|(Example::Ours(text) | Example::Quoted { text })| text)
                        .collect(),
                });
            }
        }
    }
    let mut words = BTreeMap::<String, Word>::new();
    for (word, parts) in listed {
        for (part, listed) in parts {
            let part = part_of(&part)?;
            let mut of = Vec::new();
            for sense in listed.sense {
                let number = numbers.get(&sense.synset);
                of.push(*number.ok_or_else(|| format!("{word}: no {}", sense.synset))?);
            }
            for form in listed.form {
                let form_of = &mut words.entry(form).or_default().form_of;
                if !form_of.contains(&word) {
                    form_of.push(word.clone());
                }
            }
            let senses = &mut words.entry(word.clone()).or_default().senses;
            match senses.iter_mut().find(|senses| senses.part == part) {
                Some(senses) => senses.meanings.extend(of),
                None => senses.push(Senses { part, meanings: of }),
            }
        }
    }
    Ok(be_lib_dictionary::pack(words, meanings))
}

/// The part of speech `key` stands for. Words spelled alike that have nothing else in common are
/// numbered: "n-1", "n-2".
fn part_of(key: &str) -> Result<PartOfSpeech, String> {
    match key.split('-').next() {
        Some("n") => Ok(PartOfSpeech::Noun),
        Some("v") => Ok(PartOfSpeech::Verb),
        Some("a" | "s") => Ok(PartOfSpeech::Adjective),
        Some("r") => Ok(PartOfSpeech::Adverb),
        _ => Err(format!("{key} is no part of speech this knows")),
    }
}
