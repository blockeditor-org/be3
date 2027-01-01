use super::*;

/// Edits the server never answered, each sealed by itself on the server's order, with work on
/// top: the commit holding just those the order took is found, as long as there is one.
#[test]
fn the_commit_that_holds_just_the_edits_an_order_took_is_found() {
    let store = store();
    let holding_of = |origin, parent, through, offline: bool| {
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
                origin,
                through,
            }));
        store.put(KEY, &commit).unwrap()
    };
    let holding = |parent, through, offline| holding_of(5, parent, through, offline);
    let on = sealed(&store, 1, &[commit(&store, "base\n", 1_000, None)]);
    let first = holding(on, 3, true);
    let second = holding(first, 6, true);
    let head = commit(&store, "own\n", 3_000, Some(second));
    let found = |head, through| store.holding_unanswered(head, on, &[(5, through)]).unwrap();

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
    // A session's merge of them into the order holds them too, and what is sealed on it more.
    let later = sealed(&store, 2, &[commit(&store, "base\n", 1_000, Some(on))]);
    let from_later = |head, through| {
        store
            .holding_unanswered(head, later, &[(5, through)])
            .unwrap()
    };
    let both = merged(&store, &[later, second]);
    let head = commit(&store, "own\n", 5_000, Some(both));
    for (through, holds) in [(2, Some(later)), (3, None), (6, Some(both))] {
        assert_eq!(from_later(head, through), holds, "through {through}");
    }
    let own = commit(&store, "own\n", 3_000, Some(second));
    let more = merged(&store, &[later, own]);
    assert_eq!(from_later(more, 6), None);
    // Those of two origins, one sealed on the other's.
    let other = holding_of(6, second, 2, true);
    let two = |of_first, of_other| {
        let taken = [(5, of_first), (6, of_other)];
        store.holding_unanswered(other, on, &taken).unwrap()
    };
    for (of_first, of_other, holds) in [
        (0, 0, Some(on)),
        (3, 0, Some(first)),
        (6, 0, Some(second)),
        (6, 2, Some(other)),
        (3, 2, None),
        (0, 2, None),
    ] {
        assert_eq!(two(of_first, of_other), holds, "{of_first} and {of_other}");
    }
    // A head that does not go on from there.
    assert_eq!(found(commit(&store, "other\n", 1_000, None), 3), None);
}
