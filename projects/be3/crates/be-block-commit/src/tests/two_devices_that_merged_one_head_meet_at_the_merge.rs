use super::*;

/// Two devices each merge one head into their own seal of the order: a merge of commits the other
/// side holds is held by it too, so neither the order nor the head counts twice.
#[test]
fn two_devices_that_merged_one_head_meet_at_the_merge() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let elsewhere = commit(&store, "elsewhere\n", 2_000, Some(base));
    let ours = merged(&store, &[elsewhere, sealed(&store, 2, &[base])]);
    let theirs = merged(&store, &[elsewhere, sealed(&store, 2, &[base, elsewhere])]);
    let after = commit(&store, "more\n", 5_000, Some(theirs));

    assert_eq!(
        store.common_ancestor(ours, after, None).unwrap(),
        MergeBase::Base(ours)
    );
}
