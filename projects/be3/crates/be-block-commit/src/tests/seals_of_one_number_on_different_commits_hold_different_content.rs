use super::*;

use be_block_store::ObjectStore;

/// One device starts the order from a head written beside the session, another from the commit
/// under it: their seals through one number hold the same entries on different content. A history
/// known to hold the entries alone does not hold that head.
#[test]
fn seals_of_one_number_on_different_commits_hold_different_content() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let beside = commit(&store, "beside\n", 2_000, Some(base));
    let ours = sealed(&store, 1, &[beside]);
    let theirs = sealed(&store, 1, &[base]);
    let meet = |left| store.common_ancestor(ours, theirs, left).unwrap();

    assert_eq!(meet(None), MergeBase::Base(theirs));
    assert_eq!(
        store
            .sealed_on(theirs, Some(beside), FIRST, |_| true)
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .sealed_on(theirs, Some(base), FIRST, |_| true)
            .unwrap(),
        Some((theirs, 1))
    );

    // Thinned, a head the server took from here still goes on from what it took.
    let later = commit(&store, "later\n", 3_000, Some(theirs));
    let head = commit(&store, "head\n", 4_000, Some(later));
    store.vault().store().remove(later.hash()).unwrap();
    assert_eq!(
        store.common_ancestor(ours, head, Some(beside)).unwrap(),
        MergeBase::Base(ours)
    );
}
