use super::*;

/// A build that cannot read what a block's order numbered starts it over without that, on the
/// same commit and from the same number. A seal of the order before, which waited on a device
/// away, counts lower and is not held for it: merged, not dropped. Nor is one of an order whose
/// name its maker did not know, whatever it counts.
#[test]
fn a_seal_of_an_order_started_over_holds_none_of_the_one_before() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let head = sealed(&store, 2, &[base]);
    let waiting = sealed(&store, 4, &[head]);
    let unnamed = Run {
        order: None,
        number: 0,
    };
    let unknown = sealed_in(&store, unnamed, 4, None, &[head]);
    let started_over = Run {
        order: Some(9),
        number: 1,
    };
    let first = sealed_in(&store, started_over, 5, None, &[head]);
    let later = sealed_in(&store, started_over, 7, None, &[first]);

    for ours in [waiting, unknown] {
        for (ours, theirs) in [(ours, later), (later, ours)] {
            assert_eq!(
                store.common_ancestor(ours, theirs, None).unwrap(),
                MergeBase::Base(head)
            );
        }
    }
    assert_eq!(store.get(first).unwrap().ordered.unwrap().from, Some(head));

    // One sealed before the order started over still is.
    let earlier = sealed(&store, 1, &[base]);
    let meet = store.common_ancestor(earlier, later, None).unwrap();
    assert_eq!(meet, MergeBase::Base(earlier));
}
