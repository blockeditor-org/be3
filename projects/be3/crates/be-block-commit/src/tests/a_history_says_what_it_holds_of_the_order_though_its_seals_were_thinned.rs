use super::*;

use be_block_store::ObjectStore;

/// A commit written on a seal keeps the seal's place as the server thins the seal away, and with
/// it what it holds of the order: another device's seal of the same entries is the base.
#[test]
fn a_history_says_what_it_holds_of_the_order_though_its_seals_were_thinned() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let seal = sealed(&store, 1, &[base]);
    let renamed = commit(&store, "renamed\n", 2_000, Some(seal));
    let theirs = commit(&store, "renamed again\n", 3_000, Some(renamed));
    let ours = sealed(&store, 1, &[base, renamed]);
    store.vault().store().remove(seal.hash()).unwrap();
    store.vault().store().remove(renamed.hash()).unwrap();

    assert_eq!(
        store.common_ancestor(ours, theirs, None).unwrap(),
        MergeBase::Base(ours)
    );
}
