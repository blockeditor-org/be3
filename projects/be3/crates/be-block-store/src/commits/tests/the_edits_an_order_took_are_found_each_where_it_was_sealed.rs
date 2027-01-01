use super::*;

/// Edits the server never answered, each sealed by itself on the server's order, with work on
/// top: those the order took are found, as long as each lies alone, and nothing below where both
/// sides go on from is asked for.
#[test]
fn the_edits_an_order_took_are_found_each_where_it_was_sealed() {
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
    let gone = |id: CommitId| store.vault().store().remove(id.hash()).unwrap();
    // The server lets go of most of what lies below.
    let older = commit(&store, "older\n", 500, None);
    let old = commit(&store, "old\n", 700, Some(older));
    let on = sealed(&store, 1, &[commit(&store, "base\n", 1_000, Some(old))]);
    gone(older);
    gone(old);
    let first = holding(on, 3, true);
    let second = holding(first, 6, true);
    let head = commit(&store, "own\n", 3_000, Some(second));
    let past = |head, on, taken: &[_]| store.unanswered_past(head, Some(on), taken).unwrap();
    let found = |head, through| past(head, on, &[(5, through)]);

    // None of them, one, both, and what the order numbered of the origin since.
    for (through, edits) in [
        (0, vec![]),
        (2, vec![]),
        (3, vec![first]),
        (6, vec![first, second]),
        (8, vec![first, second]),
    ] {
        assert_eq!(found(head, through), Some(edits), "through {through}");
    }
    // The order took a part of what one adds.
    assert_eq!(found(head, 4), None);
    // One that holds more than an edit says nothing of that alone.
    let mixed = holding(first, 6, false);
    let last = holding(mixed, 9, true);
    for head in [mixed, last] {
        assert_eq!(found(head, 3), Some(vec![first]));
        assert_eq!(found(head, 6), None);
    }
    assert_eq!(found(last, 9), None);
    // One kept as a stash beside a seal of the same edit is that edit again.
    let stash = holding(first, 6, false);
    let mut keeping = store.get(second).unwrap();
    keeping.parents.push(stash);
    let keeping = store.put(KEY, &keeping).unwrap();
    assert_eq!(found(keeping, 6), Some(vec![first, keeping]));
    // Those that go on from a commit both sides hold, or from an older one, merged into it.
    let later = sealed(&store, 2, &[commit(&store, "base\n", 1_000, Some(on))]);
    let both = merged(&store, &[later, second]);
    let head = commit(&store, "own\n", 5_000, Some(both));
    for (through, edits) in [(2, vec![]), (3, vec![first]), (6, vec![first, second])] {
        let found = past(head, later, &[(5, through)]);
        assert_eq!(found, Some(edits), "through {through}");
    }
    // Those of two origins, one sealed on the other's.
    let other = holding_of(6, second, 2, true);
    for (of_first, of_other, edits) in [
        (0, 0, vec![]),
        (3, 0, vec![first]),
        (3, 2, vec![first, other]),
        (6, 2, vec![first, second, other]),
        (0, 2, vec![other]),
    ] {
        let found = past(other, on, &[(5, of_first), (6, of_other)]);
        assert_eq!(found, Some(edits), "{of_first} and {of_other}");
    }
    // Where both sides go on from may be a head heard of and never fetched.
    gone(on);
    assert_eq!(
        past(other, on, &[(5, 6), (6, 2)]),
        Some(vec![first, second, other])
    );
    // What the store lacks of them can't be told.
    gone(first);
    assert_eq!(found(second, 6), None);
}
