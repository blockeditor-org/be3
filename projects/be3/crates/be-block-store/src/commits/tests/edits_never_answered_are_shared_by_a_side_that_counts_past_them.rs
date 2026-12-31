use super::*;

/// A commit that says it holds edits the server never answered, and the order as another device
/// sealed it past what the commit counts: a merge's base replays those the order holds of them.
/// What goes on from the commit says it too, until a seal of the run a merge started.
#[test]
fn edits_never_answered_are_shared_by_a_side_that_counts_past_them() {
    let store = store();
    let unanswered = |run, through| Unanswered {
        run,
        origin: 5,
        through,
    };
    let holding = |edits, parent| {
        let manifest = store.get(parent).unwrap().manifest;
        let commit = Commit::new(manifest, AUTHOR, 2_000)
            .with_parent(Some(parent))
            .with_unanswered(Some(edits));
        store.put(KEY, &commit).unwrap()
    };
    let base = commit(&store, "base\n", 1_000, None);
    let seal = sealed(&store, 1, &[base]);
    let sent = holding(unanswered(FIRST, 3), seal);
    let own = commit(&store, "own\n", 3_000, Some(sent));
    let theirs = sealed(&store, 4, &[seal]);

    let replayed = MergeBase::Replayed {
        on: Some(seal),
        shared: SharedEntries {
            order: FIRST.order,
            after: Some((0, 1)),
            through: (0, 1),
            unanswered: vec![unanswered(FIRST, 3)],
            to: (0, 4),
        },
    };
    for (ours, theirs) in [(own, theirs), (theirs, own)] {
        assert_eq!(store.common_ancestor(ours, theirs, None).unwrap(), replayed);
    }
    // What counts no more of the order holds none of them by it.
    let beside = commit(&store, "beside\n", 3_000, Some(seal));
    assert_eq!(
        store.common_ancestor(own, beside, None).unwrap(),
        MergeBase::Base(seal)
    );

    // One it holds more of, sent again later, is said once.
    let more = holding(unanswered(FIRST, 6), own);
    assert_eq!(store.get(more).unwrap().unanswered, [unanswered(FIRST, 6)]);
    let merge = merged(&store, &[theirs, more]);
    assert_eq!(store.get(merge).unwrap().unanswered, [unanswered(FIRST, 6)]);
    let next = Run { number: 1, ..FIRST };
    let over = sealed_in(&store, next, 7, &[merge]);
    assert!(store.get(over).unwrap().unanswered.is_empty());

    // Both sides go on from a commit that holds them: the base has them already.
    let on_more = [
        commit(&store, "beside\n", 3_000, Some(more)),
        sealed(&store, 8, &[more]),
    ];
    assert_eq!(
        store.common_ancestor(on_more[0], on_more[1], None).unwrap(),
        MergeBase::Base(more)
    );
}
