use super::*;
use crate::index::{BLOCK, Index, Stored, Tier};

#[test]
fn dropping_a_current_version_makes_the_next_newest_current() {
    let mut index = Index::new(2);
    let slot = [7; 32];
    let outputs = [named(1, 10), named(2, 10), named(3, 10)];
    for (version, output) in outputs.iter().enumerate() {
        index.insert(*output, 1, Stored::raw(output));
        index
            .put_result(
                named(100 + version as u8, 1),
                slot,
                version as Time,
                vec![*output],
                false,
            )
            .expect("held");
    }
    assert_eq!(index.tier(&outputs[0]), Some(Tier::Replaced));
    // The newest version's output goes, taking its result: the oldest is current again.
    assert_eq!(index.remove(&outputs[2]), vec![named(102, 1)]);
    assert_eq!(index.tier(&outputs[0]), Some(Tier::Current));
    assert!(index.result(&named(102, 1)).is_none());
    // A blob two results name stays current while one of them is.
    let shared = named(4, 10);
    index.insert(shared, 1, Stored::raw(&shared));
    index
        .put_result(named(110, 1), [8; 32], 1, vec![shared], false)
        .expect("held");
    index
        .put_result(named(111, 1), [9; 32], 1, vec![shared], false)
        .expect("held");
    index.remove_result(&named(110, 1));
    assert_eq!(index.tier(&shared), Some(Tier::Current));
    index.remove_result(&named(111, 1));
    assert_eq!(index.tier(&shared), Some(Tier::Unnamed));
    assert_eq!(index.bytes(Tier::Unnamed), BLOCK);
}
