use super::*;

/// `folders` folders of 19 notes under one, one of them holding the only plan.
fn filled(folders: u128) -> Names {
    let mut names = table();
    put(&mut names, 1, None, "Team");
    for folder in 0..folders {
        let id = 100 * (folder + 1);
        put(&mut names, id, Some(1), &format!("Project{folder:03}"));
        for note in 1..20 {
            put(&mut names, id + note, Some(id), &format!("Budget {note}"));
        }
    }
    put(&mut names, 2, Some(100), "Plan");
    names
}

#[test]
fn a_find_looks_at_what_matches_and_not_the_table() {
    let (few, many) = (filled(10), filled(500));
    // Each finds the same number of blocks in both, by a rare word, by a rare folder with a
    // common word beside it, and with nothing that has both words.
    for (text, matches) in [("plan", 1), ("project007 budget", 19), ("plan budget", 0)] {
        assert_eq!(found(&many, text).len(), matches, "{text}");
        assert_eq!(
            looked(&few, text),
            looked(&many, text),
            "{text}: fifty times the blocks are no more to look at"
        );
        assert!(looked(&many, text) < 100, "{text}: {}", looked(&many, text));
    }
    // With nothing typed they are the newest, which none before them is looked at for.
    assert_eq!(looked(&few, ""), looked(&many, ""));
    // One letter most names have: the best are found by looking at those that match.
    assert_eq!(found(&many, "b").len(), FOUND);
}
