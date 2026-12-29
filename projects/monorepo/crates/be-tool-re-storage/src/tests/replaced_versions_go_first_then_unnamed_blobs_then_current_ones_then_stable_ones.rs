use super::*;
use crate::index::{BLOCK, Index, Stored, Tier};

#[test]
fn replaced_versions_go_first_then_unnamed_blobs_then_current_ones_then_stable_ones() {
    let mut index = Index::new(2);
    let slot = [7; 32];
    // A stable result's output, used before anything else.
    let stable = named(5, 10);
    index.insert(stable, 1, Stored::raw(&stable));
    index
        .put_result(named(105, 1), [8; 32], 1, vec![stable], true)
        .expect("its output is held");
    let unnamed = named(1, 10);
    index.insert(unnamed, 2, Stored::raw(&unnamed));
    // Three versions of one output, each stored a second after the last; two are kept current.
    let outputs = [named(2, 10), named(3, 10), named(4, 10)];
    for (version, output) in outputs.iter().enumerate() {
        index.insert(*output, 10, Stored::raw(output));
        index
            .put_result(
                named(100 + version as u8, 1),
                slot,
                10 + version as Time,
                vec![*output],
                false,
            )
            .expect("its output is held");
    }
    assert_eq!(index.tier(&outputs[0]), Some(Tier::Replaced));
    assert_eq!(index.tier(&outputs[1]), Some(Tier::Current));
    assert_eq!(index.tier(&outputs[2]), Some(Tier::Current));
    assert_eq!(index.tier(&unnamed), Some(Tier::Unnamed));
    assert_eq!(index.tier(&stable), Some(Tier::Stable));

    // The stable and unnamed blobs are the least recently used, yet the replaced version's output goes first, with
    // its result; then the unnamed blob, then the current versions, and the stable output last of all.
    let evicted = index.evict(100, 0, 4 * BLOCK, usize::MAX, 1);
    assert_eq!(evicted.blobs, vec![outputs[0]]);
    assert_eq!(evicted.results, vec![named(100, 1)]);
    let evicted = index.evict(100, 0, 3 * BLOCK, usize::MAX, 1);
    assert_eq!(evicted.blobs, vec![unnamed]);
    let evicted = index.evict(100, 0, BLOCK, usize::MAX, 2);
    assert_eq!(evicted.blobs, vec![outputs[1], outputs[2]]);
    assert_eq!(index.tier(&stable), Some(Tier::Stable));
    let evicted = index.evict(100, 0, 0, usize::MAX, 1);
    assert_eq!(evicted.blobs, vec![stable]);
    assert_eq!(evicted.per_tier[Tier::Stable as usize], (1, BLOCK));
}
