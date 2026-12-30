use super::*;

/// Two devices that each moved to another branch, apart, left the blocks a mix of both: they are
/// to be written again, as one of them.
#[test]
fn blocks_two_devices_wrote_as_different_changes_are_written_again() {
    let all = [(MAIN_BRANCH, "main"), ("a", "a"), ("b", "b")];
    let [base, mut ours, theirs] = [MAIN_BRANCH, "a", "b"].map(|branch| holding(branch, &all));
    ours.writing = Some(Writing {
        over: vec![change("main")],
        since: 7,
    });
    let state = merged([&base, &ours, &theirs]);
    assert_eq!(
        (state.branch.as_str(), state.written),
        ("a", Some(change("a")))
    );
    let writing = state.writing.expect("the blocks are to be written");
    let mut over = ["main", "a", "b"].map(change);
    over.sort();
    assert_eq!((writing.over.as_slice(), writing.since), (&over[..], 7));

    let mut again = holding("a", &all);
    again.writing = None;
    assert_eq!(merged([&base, &again, &again]).writing, None);
}
