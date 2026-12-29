use super::*;
use crate::index::{BLOCK, Index, Stored, Tier};

#[test]
fn blobs_used_inside_the_window_are_kept_until_nothing_older_is_left() {
    let mut index = Index::new(1);
    // A replaced version's output used just now, the current one used long ago, and a stable one used just before.
    let (replaced, old, recent) = (named(1, 10), named(2, 10), named(3, 10));
    index.insert(replaced, 1000, Stored::raw(&replaced));
    index.insert(old, 1, Stored::raw(&old));
    index.insert(recent, 990, Stored::raw(&recent));
    for (version, output) in [replaced, old].into_iter().enumerate() {
        index
            .put_result(
                named(100 + version as u8, 1),
                [7; 32],
                version as Time,
                vec![output],
                false,
            )
            .expect("held");
    }
    index
        .put_result(named(110, 1), [8; 32], 0, vec![recent], true)
        .expect("held");
    assert_eq!(index.tier(&replaced), Some(Tier::Replaced));
    assert_eq!(index.tier(&old), Some(Tier::Current));

    // At 1050 with a window of 100, the replaced output was used inside it, so the current one used long ago goes
    // first.
    let evicted = index.evict(1050, 100, 2 * BLOCK, usize::MAX, 10);
    assert_eq!(evicted.blobs, vec![old]);
    assert_eq!(evicted.inside_window, 0);
    // Its result went with it, so the other version is current again. Nothing older is left, so blobs inside the
    // window go too, and are counted: still the first tier's, though the stable output was used longer ago.
    assert_eq!(index.tier(&replaced), Some(Tier::Current));
    let evicted = index.evict(1050, 100, BLOCK, usize::MAX, 10);
    assert_eq!(evicted.blobs, vec![replaced]);
    assert_eq!(evicted.inside_window, 1);
}
