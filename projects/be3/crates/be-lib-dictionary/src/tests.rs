use super::*;

/// A dictionary of a few words, each with one meaning, its own name as that part of speech.
fn dictionary() -> Dictionary {
    use PartOfSpeech::*;
    let (mut words, mut meanings) = (BTreeMap::<String, Word>::new(), Vec::new());
    for (word, part) in [
        ("Polish", Adjective),
        ("box", Noun),
        ("box", Verb),
        ("dog", Noun),
        ("give up", Verb),
        ("give", Verb),
        ("go", Verb),
        ("hot dog", Noun),
        ("large", Adjective),
        ("leaf", Noun),
        ("leave", Verb),
        ("love", Verb),
        ("polish", Verb),
        ("run", Verb),
        ("running", Noun),
        ("saw", Noun),
        ("see", Verb),
        ("well", Adverb),
        ("o'clock", Adverb),
    ] {
        meanings.push(Meaning {
            text: format!("{word} as {}", part.name()),
            examples: vec![format!("An example of {word}.")],
        });
        words.entry(word.to_owned()).or_default().senses.push(Senses {
            part,
            meanings: vec![meanings.len() as u32 - 1],
        });
    }
    for (form, of) in [
        ("went", "go"),
        ("gave", "give"),
        ("running", "run"),
        ("saw", "see"),
        ("leaves", "leaf"),
        ("leaves", "leave"),
    ] {
        words.entry(form.to_owned()).or_default().form_of.push(of.to_owned());
    }
    Dictionary::read(&pack(words, meanings)).unwrap()
}

/// What `text` is found as, each word with its part of speech.
fn found(text: &str) -> Vec<String> {
    let entries = dictionary().look_up(text).unwrap().entries;
    let found = entries.iter().map(|entry| {
        let said = format!("{} as {}", entry.word, entry.part.name());
        assert_eq!(entry.meanings[0].text, said);
        said
    });
    found.collect()
}

#[test]
fn a_word_is_found_as_it_is_written_and_as_what_it_is_a_form_of() {
    for (text, words) in [
        ("dog", &["dog as noun"][..]),
        ("box", &["box as noun", "box as verb"]),
        ("boxes", &["box as noun", "box as verb"]),
        ("went", &["go as verb"]),
        ("running", &["running as noun", "run as verb"]),
        ("saw", &["saw as noun", "see as verb"]),
        ("leaves", &["leaf as noun", "leave as verb"]),
        ("loved", &["love as verb"]),
        ("largest", &["large as adjective"]),
        ("dog's", &["dog as noun"]),
    ] {
        assert_eq!(found(text), words, "{text}");
    }
}

#[test]
fn a_capital_and_the_signs_around_a_word_hide_nothing() {
    assert_eq!(found("Polish"), ["Polish as adjective", "polish as verb"]);
    assert_eq!(found("polish"), ["polish as verb"]);
    assert_eq!(found("DOGS"), ["dog as noun"]);
    assert_eq!(found(" \u{201c}Dog,\u{201d} "), ["dog as noun"]);
    assert_eq!(found("o\u{2019}clock"), ["o'clock as adverb"]);
}

#[test]
fn several_words_that_are_one_are_found_as_one() {
    assert_eq!(found("give up"), ["give up as verb"]);
    assert_eq!(found("gave  up"), ["give up as verb"]);
    assert_eq!(found("gives up"), ["give up as verb"]);
    assert_eq!(found("hot dogs"), ["hot dog as noun"]);
}

#[test]
fn a_text_that_is_no_word_finds_nothing() {
    for text in ["Haus", "", "s", "…", "give up the dog", "zzz", "\u{1f600}"] {
        assert_eq!(found(text), [""; 0], "{text}");
    }
}

#[test]
fn each_word_and_meaning_of_a_file_of_many_pieces_is_found() {
    let count = 20_000;
    let words = (0..count).map(|number| {
        let senses = vec![Senses {
            part: PartOfSpeech::Noun,
            meanings: vec![number, count - 1 - number],
        }];
        let word = Word { senses, form_of: Vec::new() };
        (format!("w{number}"), word)
    });
    let meaning = |number: u32| Meaning {
        text: format!("meaning {number}"),
        examples: Vec::new(),
    };
    let file = pack(words.collect(), (0..count).map(meaning).collect());
    let dictionary = Dictionary::read(&file).unwrap();
    assert!(dictionary.0.words.len() > 2 && dictionary.0.meanings.len() > 2);
    for number in (0..count).step_by(997).chain([count - 1]) {
        let found = dictionary.look_up(&format!("w{number}")).unwrap().entries;
        let expected = [meaning(number), meaning(count - 1 - number)];
        assert_eq!(found[0].meanings, expected);
    }
}

#[test]
fn a_file_that_is_damaged_is_refused() {
    assert!(Dictionary::read(b"no dictionary").is_err());
}
