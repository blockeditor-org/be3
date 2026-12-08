use super::*;
use crate::index::{Index, Tier};

#[test]
fn blobs_used_inside_the_window_are_kept_until_nothing_older_is_left() {
    let mut index = Index::new(2);
    let slot = [7; 32];
    // A replaced version's output used just now, and a current one used long ago.
    let (replaced, current) = (named(1, 10), named(2, 10));
    index.insert(replaced, 1000);
    index.insert(current, 1);
    for (version, output) in [replaced, current, current].into_iter().enumerate() {
        index
            .put_result(
                named(100 + version as u8, 1),
                slot,
                version as Time,
                vec![output],
            )
            .expect("held");
    }
    assert_eq!(index.tier(&replaced), Some(Tier::Replaced));
    assert_eq!(index.tier(&current), Some(Tier::Current));

    // At 1050 with a window of 100, the replaced output was used inside it, so the current one goes first.
    let evicted = index.evict(1050, 100, 10, 10);
    assert_eq!(evicted.blobs, vec![current]);
    assert_eq!(evicted.inside_window, 0);
    // Nothing older is left, so the one inside the window goes too, and is counted.
    let evicted = index.evict(1050, 100, 0, 10);
    assert_eq!(evicted.blobs, vec![replaced]);
    assert_eq!(evicted.inside_window, 1);
}
