use super::*;
use crate::index::{Index, Tier};

#[test]
fn replaced_versions_go_first_then_unnamed_blobs_then_current_ones() {
    let mut index = Index::new(2);
    let slot = [7; 32];
    let unnamed = named(1, 10);
    index.insert(unnamed, 1);
    // Three versions of one output, each stored a second after the last; two are kept current.
    let outputs = [named(2, 10), named(3, 10), named(4, 10)];
    for (version, output) in outputs.iter().enumerate() {
        index.insert(*output, 10);
        index
            .put_result(
                named(100 + version as u8, 1),
                slot,
                10 + version as Time,
                vec![*output],
            )
            .expect("its output is held");
    }
    assert_eq!(index.tier(&outputs[0]), Some(Tier::Replaced));
    assert_eq!(index.tier(&outputs[1]), Some(Tier::Current));
    assert_eq!(index.tier(&outputs[2]), Some(Tier::Current));
    assert_eq!(index.tier(&unnamed), Some(Tier::Unnamed));

    // The unnamed blob is the least recently used, yet the replaced version's output goes first, with its result.
    let evicted = index.evict(100, 0, 30, 1);
    assert_eq!(evicted.blobs, vec![outputs[0]]);
    assert_eq!(evicted.results, vec![named(100, 1)]);
    let evicted = index.evict(100, 0, 20, 1);
    assert_eq!(evicted.blobs, vec![unnamed]);
    let evicted = index.evict(100, 0, 10, 1);
    assert_eq!(evicted.blobs, vec![outputs[1]]);
    assert_eq!(index.total_bytes(), 10);
    assert!(index.result(&named(102, 1)).is_some());
}
