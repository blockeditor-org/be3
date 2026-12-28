use super::*;
use crate::tests::Random;

fn some(random: &mut Random, most: usize) -> Vec<u8> {
    let words = [
        "\n",
        "\n",
        " ",
        "/*",
        "*/",
        "\"",
        "r#\"",
        "\"#",
        "\"\"\"",
        "'''",
        "//",
        "\\",
        "{",
        "}",
        "fn ",
        "let ",
        "mut ",
        "name",
        "= ",
        "[",
        "12",
        "'a'",
        "some more words here\n",
    ];
    (0..random.below(most))
        .flat_map(|_| words[random.below(words.len())].bytes())
        .collect()
}

#[test]
fn colours_kept_across_random_edits_match_colours_read_afresh() {
    for seed in 0..60 {
        let language = LANGUAGES[seed as usize % 3];
        let mut random = Random(seed);
        let mut text = some(&mut random, 4_000);
        let mut source = LexedSource::new(language, text.as_slice().into());
        for _ in 0..30 {
            let mut changes = TextChanges::NONE;
            for _ in 0..=random.below(3) {
                let at = random.below(text.len() + 1);
                let most = [3, 30, 1_000][random.below(3)];
                let delete = random.below(most).min(text.len() - at);
                let insert = some(&mut random, most);
                changes.then(&TextChanges::replace(at, delete, insert.len()));
                text.splice(at..at + delete, insert);
            }
            source = source.after(text.as_slice().into(), &changes);
            // Only some of it is asked for before the next edit.
            let start = random.below(text.len() + 1);
            let end = start + random.below(3_000).min(text.len() - start);
            let afresh = language.scopes(&text);
            assert_eq!(source.scopes_in(start..end), afresh[start..end], "{seed}");
        }
        assert_eq!(source.scopes_in(0..text.len()), language.scopes(&text));
    }
}
