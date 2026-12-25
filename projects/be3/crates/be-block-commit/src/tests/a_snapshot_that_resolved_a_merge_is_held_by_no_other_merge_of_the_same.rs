use super::*;

/// Two people merge the same two branches of a repository and resolve them differently: neither
/// snapshot holds the other's resolution, so merging one into the other starts from below both.
#[test]
fn a_snapshot_that_resolved_a_merge_is_held_by_no_other_merge_of_the_same() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let branches = [
        commit(&store, "left\n", 2_000, Some(base)),
        commit(&store, "right\n", 2_000, Some(base)),
    ];
    let resolved = |text: &str| {
        let mut snapshot = store
            .get(commit(&store, text, 3_000, None))
            .unwrap()
            .with_kind(CommitKind::Snapshot("Combined".to_owned()));
        snapshot.parents = branches.to_vec();
        store.put(KEY, &snapshot).unwrap()
    };
    let ours = resolved("left, then right\n");
    let theirs = resolved("right, then left\n");

    for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
        let MergeBase::Base(base) = store.common_ancestor(ours, theirs, None).unwrap() else {
            panic!("they share the two branches");
        };
        assert!(branches.contains(&base));
    }
}
