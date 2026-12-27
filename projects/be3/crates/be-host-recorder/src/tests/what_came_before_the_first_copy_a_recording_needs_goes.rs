use super::*;

/// Also while the run would be a report were it to end now, unless a report names it.
#[test]
fn what_came_before_the_first_copy_a_recording_needs_goes() {
    let directory = holding(
        "what_came_before_the_first_copy_a_recording_needs_goes",
        &[
            ("1-0-0", 1, 1),
            ("1-0-1", 1, 2),
            ("1-0-2", 1, 3),
            ("1-large-0a", 1, 1),
            ("1-large-0b", 1, 3),
        ],
    );
    std::fs::write(directory.0.join("1.json"), b"{}").expect("a file");
    let needs = Ours {
        first: 2,
        ..ours(true, &["1-large-0b"])
    };
    let ours = BTreeMap::from([("1-0".to_owned(), needs)]);
    let tidied = tidy(&directory.0, &names(["1-0-1"]), 1, ours);
    assert_eq!(tidied.left, 3 << 20);
    assert_eq!(left(&directory), ["1-0-1", "1-0-2", "1-large-0b"]);
}
