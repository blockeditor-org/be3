use super::*;
use be_block_protocol::Listing;

#[test]
fn a_block_deleted_after_its_folder_was_listed_is_listed_only_as_deleted_offline() {
    let refs = scoped(&refs::RefsDb::memory());
    let folder = BlockParent::Block(Uuid::from_u128(10));
    refs.listed(Listing::Children(folder), &[placed(20, folder, 2)], 5)
        .unwrap();
    refs.listed(Listing::Deleted, &[], 5).unwrap();
    let deleted = placed(20, BlockParent::Detached, 6);
    refs.note(std::slice::from_ref(&deleted)).unwrap();
    assert_eq!(
        offline_ids(&refs, Listing::Children(folder)),
        Some(Vec::new())
    );
    assert_eq!(
        offline_ids(&refs, Listing::Deleted),
        Some(vec![Uuid::from_u128(20)])
    );

    // Its folder names it no more: it stays its parent, which the server says holds it or not.
    let left_out = placed(30, folder, 7);
    refs.listed(Listing::Deleted, &[deleted, left_out.clone()], 7)
        .unwrap();
    let both = vec![Uuid::from_u128(20), Uuid::from_u128(30)];
    assert_eq!(offline_ids(&refs, Listing::Deleted), Some(both));
    refs.note(&[be_block_protocol::BlockSummary {
        held: true,
        changed: 8,
        ..left_out
    }])
    .unwrap();
    assert_eq!(
        offline_ids(&refs, Listing::Deleted),
        Some(vec![Uuid::from_u128(20)]),
        "restored"
    );
}
