use super::*;

/// A manager of a team revokes a reader of a note in it, on the team's authority, holding
/// nothing in the note's own log, and the write is lost before the server takes it. The note's
/// log as served cites no block above, yet the read that answers reads the team's log the
/// revocation names, finds it still follows, and sends it again.
#[tokio::test]
async fn a_managers_revocation_on_a_block_above_whose_write_was_lost_is_sent_again() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let manager = harness.member(&owner, "manager@example.com").await;
    let bob = harness.member(&owner, "bob@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    owner
        .grant(note, bob.account(), Access::View)
        .await
        .unwrap();
    owner
        .grant(team, manager.account(), Access::Manage)
        .await
        .unwrap();
    owner.tend().await.unwrap();
    let (relay, device) = relayed_device(&harness, &manager).await;
    let (steps, _) = device.checked_access(note).await.unwrap();
    assert!(
        steps
            .iter()
            .filter_map(be_block_keys::Step::entry)
            .all(|entry| !matches!(
                entry.record.authority(),
                Some(be_block_keys::Authority::Inherited(_))
            )),
        "the note's log already names a block above"
    );
    let logged = owner.access_log(note).await.unwrap().len();

    let revoked = lose_first_write(&relay, device.grant(note, bob.account(), Access::None)).await;
    assert!(revoked.is_err(), "the revocation's answer never arrived");
    assert_eq!(owner.access_log(note).await.unwrap().len(), logged);
    reconnect_through(&relay, &device, &manager).await;
    device.checked_access(note).await.unwrap();
    assert_eq!(
        owner.access_log(note).await.unwrap().len(),
        logged + 1,
        "the revocation on the team's authority was not sent again"
    );
    assert_eq!(
        device.take_lowerings(),
        [crate::Lowering::WentThrough(note)],
        "the revocation was not told to have gone through"
    );
    drop(relay);
    harness.stop().await;
}
