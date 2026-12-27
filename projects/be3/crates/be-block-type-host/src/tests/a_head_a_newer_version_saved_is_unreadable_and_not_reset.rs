use super::*;
use be_block_store::ObjectStore;

/// A replica that loads what a newer version sealed is unreadable and says why. No blank is
/// written over it, though this device owns the block: that would take from every device what an
/// update of this one reads.
#[test]
fn a_head_a_newer_version_saved_is_unreadable_and_not_reset() {
    with_test_types(|peer, shared, mut replicas| async move {
        let (_, unreadable) =
            opened_on_a_spoiled_head((&peer, &shared), &mut replicas, |store, [_, chunk]| {
                let mut sealed = store.get(chunk).expect("the store reads").expect("held");
                // The tag's last letter tells one seal's form from the next's.
                assert_eq!(&sealed[..4], b"be3K");
                sealed[3] = b'L';
                store.answer(chunk, sealed);
            })
            .await;
        let unreadable = unreadable.expect("a blank was written over the block");
        assert!(unreadable.contains("of a newer version"), "{unreadable}");
    });
}
