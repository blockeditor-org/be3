use super::*;

use be_block_store::ObjectStore;

/// Two devices seal the server's order at different numbers, each on its own commits: what the
/// side holding less sealed is what both hold, wherever the seals stand, whatever else they keep,
/// and though the server thinned the histories.
#[test]
fn a_merge_starts_from_the_most_of_the_order_both_sides_hold() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let stash = commit(&store, "kept\n", 1_500, Some(base));
    let meets = |ours, theirs, expected, what: &str| {
        for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
            assert_eq!(
                store.common_ancestor(ours, theirs, None).unwrap(),
                MergeBase::Base(expected),
                "{what}"
            );
        }
    };

    // Not the seal made first on the base.
    let ours = sealed(&store, 3, &[base]);
    let first = sealed(&store, 2, &[base]);
    let theirs = sealed(&store, 5, &[first]);
    meets(ours, theirs, ours, "a side that sealed twice");

    // One seal keeps a stash.
    let keeps = sealed(&store, 4, &[base, stash]);
    meets(keeps, theirs, keeps, "a seal that keeps a stash");

    // The first seal is thinned, and with it all the histories shared.
    store.vault().store().remove(first.hash()).unwrap();
    meets(ours, theirs, ours, "a thinned history");
}
