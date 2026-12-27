use super::*;

/// One nobody names goes in any case, one of a guest that runs in none before those that ended. A
/// large frame goes with the last recording of its run.
#[test]
fn past_what_all_may_hold_the_recordings_that_ended_first_go() {
    let directory = holding(
        "past_what_all_may_hold_the_recordings_that_ended_first_go",
        &[
            ("1-0-0", 80, 10),
            ("1-1-0", 80, 8),
            ("1-1-1", 80, 7),
            ("1-2-0", 80, 9),
            ("1-large-0a", 1, 7),
            ("2-0-0", 80, 1),
            ("2-1-0", 80, 6),
            ("2-large-0a", 1, 1),
            ("3-large-0a", 1, 1),
        ],
    );
    let named = names(["1-0-0", "1-1-0", "1-1-1", "1-large-0a"]);
    let ours = BTreeMap::from([
        ("2-0".to_owned(), ours(true, &["2-large-0a"])),
        ("2-1".to_owned(), ours(false, &["2-large-0a"])),
    ]);
    let tidied = tidy(&directory.0, &named, 2, ours);
    let expected = Tidied {
        left: 162 << 20,
        lost: names(["1-1-0", "1-1-1"]),
        crowded: names(["2-1"]),
    };
    assert_eq!(tidied, expected);
    let kept = ["1-0-0", "1-large-0a", "2-0-0", "2-large-0a"];
    assert_eq!(left(&directory), kept);
}
