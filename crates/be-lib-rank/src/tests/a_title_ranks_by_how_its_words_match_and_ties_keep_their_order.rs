use super::*;

/// Titles rank by how a word matches them: the whole title, then its start, then the start of
/// one of its words, then anywhere in it, then its letters scattered in order; one it does not
/// match is left out, and titles that match alike keep their order.
#[test]
fn a_title_ranks_by_how_its_words_match_and_ties_keep_their_order() {
    let titles = [
        "a scattered notebook",
        "Footnotes",
        "My notes",
        "Notes",
        "Notebook",
        "Nothing here",
        "note",
        "Pinned notes",
    ];
    let score = |title: &&str, query: &str| fuzzy_score(title, &[], "", query);
    let ranked: Vec<&str> = rank(&titles, "note", score)
        .into_iter()
        .map(|index| titles[index])
        .collect();
    assert_eq!(
        ranked,
        [
            "note",                 // exact
            "Notes",                // prefix, before the tie after it
            "Notebook",             // prefix, kept in its order
            "a scattered notebook", // the start of a word
            "My notes",             // the start of a word, kept in its order
            "Pinned notes",         // the start of a word, kept in its order
            "Footnotes",            // inside a word
            "Nothing here",         // its letters in order, apart
        ],
    );

    let scattered = ["Nothing", "n o t e", "Not even"];
    let ranked: Vec<&str> = rank(&scattered, "note", |title: &&str, query: &str| {
        fuzzy_score(title, &[], "", query)
    })
    .into_iter()
    .map(|index| scattered[index])
    .collect();
    assert_eq!(
        ranked,
        ["Not even", "n o t e"],
        "letters in order but apart match last, the closer first, and a title without them not at all"
    );
}
