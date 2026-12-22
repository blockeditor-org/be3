use super::*;

/// A merge starts a new run and holds what no number says, so the run goes on from it: its first
/// seal, and the next. The merge itself is no seal, in its own run or the one before, and a seal
/// of the run before is held by the run's, which the server lets begin only with all of it.
#[test]
fn a_run_goes_on_from_the_merge_that_starts_it() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let elsewhere = commit(&store, "elsewhere\n", 2_000, Some(base));
    let stash = sealed(&store, 3, &[base]);
    let manifest = store.get(stash).unwrap().manifest;
    let mut merge = Commit::new(manifest, AUTHOR, 3_000).with_kind(CommitKind::Merge);
    merge.parents = vec![elsewhere, stash];
    let merge = store.put(KEY, &merge).unwrap();
    let next = Run {
        number: 1,
        ..Run::FIRST
    };
    let first = sealed_in(&store, next, 4, None, &[merge]);
    let second = sealed_in(&store, next, 6, None, &[first]);

    for seal in [first, second] {
        let ordered = store.get(seal).unwrap().ordered.unwrap();
        assert_eq!((ordered.run, ordered.from), (next, Some(merge)));
    }
    for (on, run) in [(Some(base), Run::FIRST), (Some(elsewhere), next)] {
        let found = store.sealed_on(merge, on, run, |_| true).unwrap();
        assert!(found.is_none_or(|(seal, _)| seal == stash), "{found:?}");
        let offline = store.sealed_offline_on(merge, on, |_, _| true).unwrap();
        assert_eq!(offline, None);
    }
    let found = store.sealed_on(second, Some(merge), next, |_| true);
    assert_eq!(found.unwrap(), Some((second, 6)));

    // Kept on a device that did not hear the merge.
    let waiting = sealed(&store, 2, &[base]);
    let meet = store.common_ancestor(waiting, second, None).unwrap();
    assert_eq!(meet, MergeBase::Base(waiting));
}
