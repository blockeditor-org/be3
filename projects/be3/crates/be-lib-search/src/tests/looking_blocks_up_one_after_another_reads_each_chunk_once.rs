use super::*;

/// As an indexer does with each block of a workspace new to the device.
#[test]
fn looking_blocks_up_one_after_another_reads_each_chunk_once() {
    let mut store = Store::default();
    let mut index = Index::default();
    apply(
        &mut index,
        &mut store,
        id(1),
        Batch {
            put: (0..3000).map(|n| put(n, 0, 1)).collect(),
            ..Batch::default()
        },
    );
    store.reads.borrow_mut().clear();

    let mut table = index.table();
    for n in 0..3000 {
        let found = run(table.entries_of(&store, &doc(n).block)).unwrap();
        assert_eq!(found.len(), 1, "document {n} is in the index");
    }
    let reads = store.reads.borrow().len();
    assert!(reads < 30, "3000 blocks took {reads} reads");
}
