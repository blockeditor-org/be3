use super::*;
use crate::index::{BLOCK, Index, Stored, Tier};

#[test]
fn too_many_blobs_drop_the_unnamed_ones_first() {
    let mut index = Index::new(1);
    // Two versions of an output, used before the inputs beside them.
    let outputs = [named(1, 10), named(2, 10)];
    for (version, output) in outputs.iter().enumerate() {
        index.insert(*output, 1, Stored::raw(output));
        index
            .put_result(
                named(100 + version as u8, 1),
                [7; 32],
                version as Time,
                vec![*output],
                false,
            )
            .expect("held");
    }
    let inputs = [named(3, 10), named(4, 10), named(5, 10)];
    for (at, input) in inputs.iter().enumerate() {
        index.insert(*input, 10 + at as Time, Stored::raw(input));
    }
    assert_eq!(index.tier(&outputs[0]), Some(Tier::Replaced));

    // Room enough on the disk: only the count is too high, so the inputs used longest ago go.
    let evicted = index.evict(100, 0, u64::MAX, 3, 10);
    assert_eq!(evicted.blobs, inputs[..2]);
    // Then the disk is too full, and the replaced output goes before the input.
    let evicted = index.evict(100, 0, 2 * BLOCK, 3, 10);
    assert_eq!(evicted.blobs, outputs[..1]);
}
