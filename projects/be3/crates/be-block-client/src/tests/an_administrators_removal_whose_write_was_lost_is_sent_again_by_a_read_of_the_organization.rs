use super::*;

/// An administrator's device removes an administrator who can read a team, which lowers them in both logs, and the write (the member
/// record and the revocation in the team, in one op) is lost before the server takes it. The
/// device's next read of the organization's log finds the removal missing while it still
/// follows the log, and sends it again: both logs hold it, and the person is told it went
/// through, for each.
#[tokio::test]
async fn an_administrators_removal_whose_write_was_lost_is_sent_again_by_a_read_of_the_organization()
 {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let bob = harness.member(&owner, "bob@example.com").await;
    let team = workspace(&owner, "Team").await;
    owner
        .grant(team, bob.account(), Access::View)
        .await
        .unwrap();
    owner
        .set_role(
            bob.account(),
            be_block_protocol::OrganizationRole::Administrator,
        )
        .await
        .unwrap();
    let (relay, device) = relayed_device(&harness, &owner).await;
    let organization = device.organization();
    device.checked_access(team).await.unwrap();
    let logged = owner.access_log(team).await.unwrap().len();
    let members = owner.checked_organization().await.unwrap().unwrap();

    let removed = lose_first_write(&relay, device.remove_member(bob.account())).await;
    assert!(removed.is_err(), "the removal's answer never arrived");
    reconnect_through(&relay, &device, &owner).await;
    device.checked_organization().await.unwrap();
    let after = owner.checked_organization().await.unwrap().unwrap();
    assert_ne!(after.head, members.head, "the removal was not sent again");
    assert!(
        after.member(bob.account().into_bytes()).is_none(),
        "the organization's log still names the removed member"
    );
    assert_eq!(
        owner.access_log(team).await.unwrap().len(),
        logged + 1,
        "the team's log does not hold the revocation"
    );
    assert_eq!(
        device.take_lowerings(),
        [
            crate::Lowering::WentThrough(organization),
            crate::Lowering::WentThrough(team)
        ],
        "the removal was not told to have gone through, for each log"
    );
    assert!(device.keys().is_unsure(organization).is_none());
    drop(relay);
    harness.stop().await;
}
