use super::*;

/// Two devices each merge one head into their own seal of the order: a merge of commits the other
/// side holds is held by it too, so neither the order nor the head counts twice.
#[test]
fn two_devices_that_merged_one_head_meet_at_the_merge() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let elsewhere = commit(&store, "elsewhere\n", 2_000, Some(base));
    let merge = |seal: CommitId, time| {
        let manifest = store.get(seal).unwrap().manifest;
        let mut merge = Commit::new(manifest, AUTHOR, time).with_kind(CommitKind::Merge);
        merge.parents = vec![elsewhere, seal];
        store.put(KEY, &merge).unwrap()
    };
    let ours = merge(sealed(&store, 2, &[base]), 3_000);
    let theirs = merge(sealed(&store, 2, &[base, elsewhere]), 4_000);
    let after = commit(&store, "more\n", 5_000, Some(theirs));

    assert_eq!(
        store.common_ancestor(ours, after, None).unwrap(),
        MergeBase::Base(ours)
    );
}
