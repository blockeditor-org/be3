use super::*;

/// `Refs::edits_wait` finds a block's rows by the key of a row keyed by the block alone.
#[test]
fn a_place_key_begins_with_its_blocks_own_and_every_key_reads_back() {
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
    let before = CommitId::from_hash(Hash::from_bytes([3; 32]));
    let replaced = row(Table::Replaced, &ReplacedKey { block, before }, &());
    let read: ReplacedKey = replaced.key().unwrap();
    assert_eq!((read.block, read.before), (block, before));
}
