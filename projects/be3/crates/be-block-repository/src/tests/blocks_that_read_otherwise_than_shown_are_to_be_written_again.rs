use super::*;

/// What two devices did apart leaves the blocks a mix wherever one showed another change or
/// branch and the other did too, or changed what it showed: they are to be written again, as a
/// change the checkout has. Neither device's changes are lost.
#[test]
fn blocks_that_read_otherwise_than_shown_are_to_be_written_again() {
    let all = [(MAIN_BRANCH, "main"), ("a", "a"), ("bb", "b")];
    let base = holding(MAIN_BRANCH, &all);
    let mut moved = holding("a", &all);
    moved.written.over = vec![change("main")];
    moved.written.since = 7;
    let other = holding("bb", &all);
    let made = holding("new", &[("new", "main"), ("a", "a"), ("bb", "b")]);
    let edited = holding(
        MAIN_BRANCH,
        &[(MAIN_BRANCH, "edited"), ("a", "a"), ("bb", "b")],
    );
    // One device made a branch of the one the other moved to, which is gone with that.
    let took = holding("new", &[(MAIN_BRANCH, "main"), ("new", "a"), ("bb", "b")]);
    for (ours, theirs, over) in [
        (&moved, &other, &["main", "a", "b"][..]),
        (&moved, &made, &["main", "a"]),
        (&moved, &edited, &["main", "a", "edited"]),
        (&edited, &moved, &["main", "a", "edited"]),
        (&moved, &took, &["main", "a"]),
    ] {
        let state = merged([&base, ours, theirs]);
        let shown = if ours == &edited { theirs } else { ours };
        assert_eq!(state.branch, shown.branch);
        assert_eq!(state.working(), shown.working());
        let mut over: Vec<CommitId> = over.iter().map(|name| change(name)).collect();
        over.sort();
        assert_eq!((state.written.over, state.written.since), (over, 7));
        let kept = |change: &CommitId| state.changes.values().any(|kept| kept == change);
        let changes = ours.changes.values().chain(theirs.changes.values());
        assert!(
            changes
                .filter(|change| **change != self::change("main"))
                .all(kept)
        );
    }

    // The branch made is shown by the device that merges, whose blocks still read as its change.
    let state = merged([&base, &made, &moved]);
    assert_eq!(
        (state.branch.as_str(), state.working()),
        ("new", Some(change("main")))
    );
    assert!(state.unwritten());
    // One device alone moved, or has finished what both have.
    let mut done = moved.clone();
    done.written.over.clear();
    assert_eq!(merged([&base, &done, &base]), done);
    assert_eq!(merged([&moved, &done, &moved]), done);
}
