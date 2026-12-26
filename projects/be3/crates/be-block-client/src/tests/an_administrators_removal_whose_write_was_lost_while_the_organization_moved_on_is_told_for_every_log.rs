use super::*;

/// An administrator's device removes an administrator who can read a team, which lowers them in both logs, and the write (the member
/// record and the revocation in the team, in one op) is lost before the server takes it.
/// Meanwhile another device adds a member, so the removal no longer follows the organization's
/// log. The next read of that log sends nothing, and the person is told the removal did not go
/// through for the organization and for the team both; a read of the team's log then finds
/// nothing left to tell.
#[tokio::test]
async fn an_administrators_removal_whose_write_was_lost_while_the_organization_moved_on_is_told_for_every_log()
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

    let removed = lose_first_write(&relay, device.remove_member(bob.account())).await;
    assert!(removed.is_err(), "the removal's answer never arrived");
    harness.member(&owner, "carol@example.com").await;
    reconnect_through(&relay, &device, &owner).await;
    device.checked_organization().await.unwrap();
    assert_eq!(
        device.take_lowerings(),
        [
            crate::Lowering::DidNotGoThrough(organization),
            crate::Lowering::DidNotGoThrough(team)
        ],
        "the removal was not told to have not gone through, for each log"
    );
    assert!(
        owner
            .checked_organization()
            .await
            .unwrap()
            .unwrap()
            .member(bob.account().into_bytes())
            .is_some(),
        "the removal landed"
    );
    device.checked_access(team).await.unwrap();
    assert!(device.take_lowerings().is_empty());
    assert!(device.keys().is_unsure(team).is_none());
    assert_eq!(owner.access_log(team).await.unwrap().len(), logged);
    drop(relay);
    harness.stop().await;
}
