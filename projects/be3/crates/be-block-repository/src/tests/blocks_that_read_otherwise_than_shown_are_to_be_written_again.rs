use super::*;

/// What two devices did apart leaves the blocks a mix wherever one showed another change
/// and the other did too, or sealed what it showed: they are to be written again, as a
/// change the checkout has. Neither device's changes are lost.
#[test]
fn blocks_that_read_otherwise_than_shown_are_to_be_written_again() {
    let all = [(MAIN_BRANCH, "main"), ("a", "a"), ("bb", "b")];
    let base = holding(MAIN_BRANCH, &all);
    let mut moved = holding("a", &all);
    moved.written.over = vec![change("main")];
    let other = holding("bb", &all);
    let mut made = holding("new", &[("new", "main"), ("a", "a"), ("bb", "b")]);
    made.written = base.written.clone();
    let edited = holding(
        MAIN_BRANCH,
        &[(MAIN_BRANCH, "edited"), ("a", "a"), ("bb", "b")],
    );
    // One device made a branch of the one the other moved to, which is gone with that.
    let took = holding("new", &[(MAIN_BRANCH, "main"), ("new", "a"), ("bb", "b")]);
    for (ours, theirs, over) in [
        (&moved, &other, &["main", "a", "b"][..]),
        (&moved, &made, &["main"]),
        (&made, &moved, &["main"]),
        (&moved, &edited, &["main", "a", "edited"]),
        (&edited, &moved, &["main", "a", "edited"]),
        (&moved, &took, &["main", "a"]),
    ] {
        let state = merged([&base, ours, theirs]);
        let shown = if ours == &moved { ours } else { theirs };
        assert_eq!(state.branch, shown.branch);
        assert_eq!(state.working(), shown.working());
        let mut over: Vec<CommitId> = over.iter().map(|name| change(name)).collect();
        over.sort();
        assert_eq!(state.written.over, over);
        let kept = |change: &CommitId| state.changes.values().any(|kept| kept == change);
        let changes = ours.changes.values().chain(theirs.changes.values());
        assert!(
            changes
                .filter(|change| **change != self::change("main"))
                .all(kept)
        );
    }

    // One device alone moved, or has finished what both have.
    let mut done = moved.clone();
    done.written.over.clear();
    assert_eq!(merged([&base, &done, &base]), done);
    assert_eq!(merged([&moved, &done, &moved]), done);
    // One finished what the other moved on from: the blocks are a mix of what both wrote.
    let mut over = vec![change("a"), change("b")];
    over.sort();
    for sides in [[&moved, &other, &done], [&moved, &done, &other]] {
        let state = merged(sides);
        assert_eq!(state.branch, "bb");
        assert_eq!(state.written.over, over);
    }
}
