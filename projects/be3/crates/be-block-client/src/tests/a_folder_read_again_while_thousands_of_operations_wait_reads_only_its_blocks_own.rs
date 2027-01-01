use super::*;
use crate::refs::{Defining, Moving, Op};

/// A device that moved thousands of blocks offline reads a folder again as each
/// child joins it: laying what waits in the outbox over each summary reads only that block's own
/// operations, so the work per child stays bounded however much waits.
#[test]
fn a_folder_read_again_while_thousands_of_operations_wait_reads_only_its_blocks_own() {
    const CHILDREN: u128 = 200;
    const WAITING: u128 = 2000;
    let db = refs::RefsDb::memory();
    let refs = scoped(&db);
    let folder = BlockParent::Block(Uuid::from_u128(10));
    let elsewhere = BlockParent::Block(Uuid::from_u128(11));
    let listing = Listing::Children(folder);
    for moved in 0..WAITING {
        refs.push(Op::Move(Moving {
            block: Uuid::from_u128((moved + 1) << 80),
            parent: elsewhere,
            from: None,
            unplaced: None,
        }))
        .unwrap();
    }
    // One child has a definition of its own waiting, which its summary shows.
    let defined = Uuid::from_u128(100);
    refs.push(Op::Define(Defining {
        block: defined,
        metadata: vec![7],
        references: Vec::new(),
        from: None,
    }))
    .unwrap();

    let mut children = Vec::new();
    let mut most = 0;
    for child in 0..CHILDREN {
        let id = (child * 0x9e37_79b9_7f4a_7c15) % (1 << 64) + 100;
        let sequence = child as u64 + 1;
        children.push(placed(id, folder, sequence));
        let before = refs.outbox_visited();
        refs.listed(listing, &children, sequence).unwrap();
        most = most.max(refs.outbox_visited() - before);
    }
    assert!(
        most <= 1,
        "reading the folder again read {most} waiting operations",
    );
    let summary = refs.summary(defined).unwrap();
    assert_eq!(
        summary.metadata,
        vec![7],
        "the definition waiting is laid over its block's summary",
    );
}
