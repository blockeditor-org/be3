use super::*;

/// What is under way was checked against one account's access: once another account or
/// organization opens, or the account signs out, it is all forgotten.
#[test]
fn what_is_under_way_is_forgotten_for_another_account() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Typed::default();
    let (first, second) = (
        Some((Uuid::from_u128(1), Uuid::from_u128(2))),
        Some((Uuid::from_u128(3), Uuid::from_u128(2))),
    );

    transfers.hold_for(first);
    transfers.queue_placement(
        &mut host,
        Change::own(),
        Uuid::new_v4(),
        Uuid::from_u128(0xa),
        folder,
        false,
    );
    assert!(!transfers.hold_for(first), "the same account keeps it");
    assert!(!transfers.is_empty());
    assert!(transfers.hold_for(second), "another account forgets it");
    assert!(transfers.is_empty());

    transfers.queue_placement(
        &mut host,
        Change::own(),
        Uuid::new_v4(),
        Uuid::from_u128(0xa),
        folder,
        false,
    );
    assert!(transfers.hold_for(None), "signing out forgets it");
    assert!(transfers.is_empty());
}
