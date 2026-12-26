use super::*;

/// A seal that keeps a stash has two parents, as a merge does, and holds the entries it sealed
/// besides them: a side with both parents and less of the order holds less than it. Nor does any
/// side hold what a device numbered itself.
#[test]
fn a_seal_that_keeps_a_stash_is_held_only_as_far_as_its_order_is() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let stash = commit(&store, "kept\n", 1_500, Some(base));
    let meet = |ours, theirs| store.common_ancestor(ours, theirs, None).unwrap();

    let less = sealed(&store, 4, &[base, stash]);
    let more = sealed(&store, 6, &[base, stash]);
    assert_eq!(meet(less, more), MergeBase::Base(less));
    assert_eq!(meet(more, less), MergeBase::Base(less));

    // The server's order through 3, then an entry of its own: not the server's 4.
    let numbered = sealed(&store, 3, &[base]);
    let own = sealed_by(&store, 4, Some(7), &[numbered, stash]);
    let ahead = sealed(&store, 5, &[base, stash]);
    assert_eq!(meet(own, ahead), MergeBase::Base(numbered));
    assert_eq!(meet(ahead, own), MergeBase::Base(numbered));

    // As much of the server's order on both sides leaves its own entry apart all the same.
    let level = sealed(&store, 3, &[base, stash]);
    assert_eq!(meet(own, level), MergeBase::Base(numbered));
    assert_eq!(meet(level, own), MergeBase::Base(level));

    // A stash two sides both keep is in neither's content.
    let other = sealed_by(&store, 4, Some(8), &[base, stash]);
    let own = sealed_by(&store, 4, Some(7), &[base, stash]);
    assert_eq!(meet(own, other), MergeBase::Base(base));
}
