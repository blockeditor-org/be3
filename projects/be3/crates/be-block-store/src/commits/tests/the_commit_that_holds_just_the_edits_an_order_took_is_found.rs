use super::*;

/// Edits the server never answered, each sealed by itself on the server's order, with work on
/// top: the commit holding just those the order took is found, as long as there is one.
#[test]
fn the_commit_that_holds_just_the_edits_an_order_took_is_found() {
    let store = store();
    let holding = |parent, through, offline: bool| {
        let seal = SealedThrough {
            run: Run {
                order: 9,
                number: 0,
            },
            sequence: through,
            offline: true,
        };
        let manifest = store.get(parent).unwrap().manifest;
        let commit = Commit::new(manifest, AUTHOR, 2_000)
            .with_parent(Some(parent))
            .with_sealed_through(offline.then_some(seal))
            .with_unanswered(Some(Unanswered {
                run: FIRST,
                origin: 5,
                through,
            }));
        store.put(KEY, &commit).unwrap()
    };
    let on = sealed(&store, 1, &[commit(&store, "base\n", 1_000, None)]);
    let first = holding(on, 3, true);
    let second = holding(first, 6, true);
    let head = commit(&store, "own\n", 3_000, Some(second));
    let shared = |after| SharedEntries {
        order: FIRST.order,
        after: Some((0, after)),
        through: (0, 1),
        unanswered: store.unanswered(first).unwrap(),
        to: (0, 9),
    };
    let found = |head, through| {
        store
            .holding_unanswered(head, on, &shared(1), through)
            .unwrap()
    };

    // None of them, one, both, and what the order numbered of the origin since.
    for (through, holds) in [(0, on), (2, on), (3, first), (6, second), (8, second)] {
        assert_eq!(found(head, through), Some(holds), "through {through}");
    }
    // Between two commits the order took what no commit holds by itself.
    assert_eq!(found(head, 4), None);
    // One that holds more than those edits is no commit of just them.
    let mixed = holding(first, 6, false);
    assert_eq!(found(mixed, 3), Some(first));
    assert_eq!(found(mixed, 6), None);
    // Nor is what was sealed on top of that, though it says no more of them itself.
    let last = holding(mixed, 9, true);
    assert_eq!(found(last, 3), Some(first));
    for through in [6, 9] {
        assert_eq!(found(last, through), None, "through {through}");
    }
    // Nor does one where both sides hold more of the order than the commit they go on from.
    let past = store.holding_unanswered(head, on, &shared(0), 0);
    assert_eq!(past.unwrap(), None);
    // A head that does not go on from there.
    assert_eq!(found(commit(&store, "other\n", 1_000, None), 3), None);
}
