use be_block_protocol::OrganizationRole;

use super::*;

/// An administrator revokes a reader in a team they hold nothing in, on the organization's
/// authority, and the write is lost before the server takes it. The log as served cites no
/// authority outside it, yet the read that answers reads the organization's log for the
/// revocation, finds it still follows, and sends it again: the person is told it went through.
#[tokio::test]
async fn an_administrators_revocation_on_the_organizations_authority_whose_write_was_lost_is_sent_again()
 {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let deputy = harness.member(&owner, "deputy@example.com").await;
    let bob = harness.member(&owner, "bob@example.com").await;
    let team = workspace(&owner, "Team").await;
    owner
        .grant(team, bob.account(), Access::View)
        .await
        .unwrap();
    owner
        .set_role(deputy.account(), OrganizationRole::Administrator)
        .await
        .unwrap();
    owner.tend().await.unwrap();
    let (relay, device) = relayed_device(&harness, &deputy).await;
    let me = device.account().into_bytes();
    let (_, checked) = device.checked_access(team).await.unwrap();
    assert!(
        checked
            .holding(
                be_block_keys::LogKind::Block,
                me,
                be_block_keys::Level::View
            )
            .is_none(),
        "the administrator holds something in the team's own log"
    );
    let logged = owner.access_log(team).await.unwrap().len();

    let revoked = lose_first_write(&relay, device.grant(team, bob.account(), Access::None)).await;
    assert!(revoked.is_err(), "the revocation's answer never arrived");
    assert_eq!(owner.access_log(team).await.unwrap().len(), logged);
    reconnect_through(&relay, &device, &deputy).await;
    device.checked_access(team).await.unwrap();
    assert_eq!(
        owner.access_log(team).await.unwrap().len(),
        logged + 1,
        "the revocation on the organization's authority was not sent again"
    );
    assert_eq!(
        device.take_lowerings(),
        [crate::Lowering::WentThrough(team)],
        "the revocation was not told to have gone through"
    );
    assert!(device.keys().is_unsure(team).is_none());
    drop(relay);
    harness.stop().await;
}
