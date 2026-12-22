use super::*;

/// An administrator's device removes a member who can read a team, and the write (the member
/// record and the revocation in the team, in one op) is lost before the server takes it. The
/// member record lowers no one in the organization's log, so only the team's log is unsure.
/// Meanwhile another device adds a member to the organization. The next read of the team finds
/// the revocation still follows its log and sends the removal again, which the server refuses,
/// as its member record no longer follows the organization's: the person is told it did not go
/// through, for the organization, whose members it was to change, and for the team.
#[tokio::test]
async fn a_member_removal_whose_write_was_lost_and_is_refused_when_sent_again_is_told_to_have_not_gone_through()
 {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let bob = harness.member(&owner, "bob@example.com").await;
    let team = workspace(&owner, "Team").await;
    owner
        .grant(team, bob.account(), Access::View)
        .await
        .unwrap();
    let (relay, device) = relayed_device(&harness, &owner).await;
    let organization = device.organization();
    device.checked_access(team).await.unwrap();
    let logged = owner.access_log(team).await.unwrap().len();

    let removed = lose_first_write(&relay, device.remove_member(bob.account())).await;
    assert!(removed.is_err(), "the removal's answer never arrived");
    assert!(device.keys().is_unsure(organization).is_none());
    harness.member(&owner, "carol@example.com").await;
    reconnect_through(&relay, &device, &owner).await;
    let writes = relay.count(|method, _| method == be_block_protocol::server::__args::SERVER_WRITE);
    device.checked_access(team).await.unwrap();
    assert_eq!(*writes.borrow(), 1, "the removal was not sent again");
    assert_eq!(
        device.take_lowerings(),
        [
            crate::Lowering::DidNotGoThrough(organization),
            crate::Lowering::DidNotGoThrough(team)
        ],
        "the refused removal was not told to have not gone through"
    );
    assert!(device.keys().is_unsure(team).is_none());
    assert_eq!(owner.access_log(team).await.unwrap().len(), logged);
    drop(relay);
    harness.stop().await;
}
