use super::*;

/// Of the guests that run the one that was given nothing the longest goes first, with the large
/// frames it alone was given.
#[test]
fn guests_that_run_hold_no_more_than_all_may() {
    let directory = holding(
        "guests_that_run_hold_no_more_than_all_may",
        &[
            ("1-0-0", 10, 1),
            ("1-1-0", 10, 2),
            ("1-2-0", 10, 3),
            ("1-large-0a", 100, 1),
            ("1-large-0b", 100, 1),
            ("1-large-0c", 100, 1),
        ],
    );
    let ours = BTreeMap::from([
        ("1-0".to_owned(), ours(true, &["1-large-0a", "1-large-0b"])),
        ("1-1".to_owned(), ours(true, &["1-large-0b"])),
        ("1-2".to_owned(), ours(true, &["1-large-0b", "1-large-0c"])),
    ]);
    let tidied = tidy(&directory.0, &BTreeSet::new(), 1, ours);
    assert_eq!(tidied.left, 220 << 20);
    assert_eq!(tidied.crowded, names(["1-0"]));
    let kept = ["1-1-0", "1-2-0", "1-large-0b", "1-large-0c"];
    assert_eq!(left(&directory), kept);
}
