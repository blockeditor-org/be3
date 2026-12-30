use super::*;

/// A device seals the order through 2 from an older commit than the head another device goes on,
/// makes an edit of its own on that and merges the head. The head lacks the two entries, and the
/// seal the head: what both sides hold is the head with the entries replayed on it.
#[test]
fn no_commit_need_hold_all_that_two_sides_of_a_merge_do() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let head = commit(&store, "head\n", 2_000, Some(base));
    let seal = sealed(&store, 2, &[base]);
    let own = commit(&store, "own\n", 3_000, Some(seal));
    let ours = merged(&store, &[head, own]);
    let theirs = sealed(&store, 3, &[head]);

    let replayed = MergeBase::Replayed {
        on: Some(head),
        shared: SharedEntries {
            order: FIRST.order,
            after: None,
            through: (0, 2),
            unanswered: Vec::new(),
            to: (0, 3),
        },
    };
    for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
        assert_eq!(store.common_ancestor(ours, theirs, None).unwrap(), replayed);
    }

    // Without an edit of its own, its merge holds just that.
    let ours = merged(&store, &[head, seal]);
    assert_eq!(
        store.common_ancestor(ours, theirs, None).unwrap(),
        MergeBase::Base(ours)
    );

    // Nor need any hold the entries at all: the seal the other side counts them by was thinned.
    let seal = sealed(&store, 2, &[base]);
    let later = commit(&store, "later\n", 5_000, Some(seal));
    let ours = sealed(&store, 3, &[base]);
    store.vault().store().remove(seal.hash()).unwrap();
    let MergeBase::Replayed { on, shared } = store.common_ancestor(ours, later, None).unwrap()
    else {
        panic!("no commit holds what both do");
    };
    assert_eq!((on, shared.through), (Some(base), (0, 2)));
}
