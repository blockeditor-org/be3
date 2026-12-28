use super::*;

/// Whatever table a block's row is in, its key begins as the key of a row keyed by the block alone,
/// by which `Refs::edits_wait` finds them all.
#[test]
fn a_blocks_keys_all_begin_with_its_own_and_read_back() {
    let block = Uuid::new_v4();
    let own = row(Table::Head, &block, &());
    assert_eq!(own.key::<Uuid>().unwrap(), block);
    for place in [0, 1, 255, 256, u64::MAX] {
        let row = row(Table::JournalEntry, &place_key(block, place), &());
        assert!(row.key.starts_with(&own.key), "at {place}");
        let read: PlaceKey = row.key().unwrap();
        assert_eq!((read.block, read.place), (block, place));
    }
    for listing in [Listing::Deleted, Listing::Children(BlockParent::Root)] {
        let row = listing_entry_row(&listing, block);
        let read: ListingEntryKey = row.key().unwrap();
        assert_eq!((read.listing, read.block), (listing, block));
        let row = super::row(Table::Listing, &listing, &7_u64);
        assert_eq!(row.key::<Listing>().unwrap(), listing);
    }
    let commit = CommitId::from_hash(Hash::from_bytes([3; 32]));
    let replaced = row(Table::Replaced, &commit, &());
    assert_eq!(replaced.key::<CommitId>().unwrap(), commit);
}
