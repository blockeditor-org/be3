use super::*;

#[test]
fn a_recovery_phrase_round_trips_through_its_words() {
    let phrase = RecoveryPhrase::generate();
    assert_eq!(phrase.words().len(), 12);
    let typed = phrase.to_string().to_uppercase().replace(' ', "  \n");
    assert_eq!(RecoveryPhrase::parse(&typed).unwrap(), phrase);
    assert_eq!(
        RecoveryPhrase::parse(&typed).unwrap().secret().public(),
        phrase.secret().public()
    );

    let numbered: Vec<String> = (1..)
        .zip(phrase.words())
        .map(|(at, word)| format!("{at}. {word}"))
        .collect();
    for shown in [numbered.join("    "), numbered.join("\n")] {
        assert_eq!(RecoveryPhrase::parse(&shown), Ok(phrase.clone()));
    }

    // `word` is a word of the list too: eleven of them, and the last that sums up.
    let eleven = "word abandon word ability word able word about word above word";
    let last = (bip39::Language::English.word_list().iter())
        .map(|last| format!("{eleven} {last}"))
        .find(|words| RecoveryPhrase::parse(words).is_ok())
        .expect("some last word sums up");
    for words in ["zoo ".repeat(11) + "wrong", last] {
        let whole = RecoveryPhrase::parse(&words).unwrap();
        let labelled = |label: &str, end: &str| {
            (1..)
                .zip(words.split(' '))
                .map(|(at, word)| format!("{label}{at}{end} {word}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        for shown in [
            labelled("Word ", ":"),
            labelled("", "."),
            labelled("", ""),
            words.replace(' ', "\u{200b} \u{feff}"),
            words.replace('o', "o\u{ad}"),
        ] {
            assert_eq!(
                RecoveryPhrase::parse(&shown),
                Ok(whole.clone()),
                "{shown:?}"
            );
        }
    }

    let mut words = phrase.words();
    words.swap(0, 1);
    if words[0] != words[1] {
        assert_ne!(
            RecoveryPhrase::parse(&words.join(" ")).ok(),
            Some(phrase.clone()),
            "a phrase with its words swapped opened the same secret"
        );
    }
    assert_eq!(RecoveryPhrase::parse("not a phrase"), Err(KeyError::Phrase));
}
