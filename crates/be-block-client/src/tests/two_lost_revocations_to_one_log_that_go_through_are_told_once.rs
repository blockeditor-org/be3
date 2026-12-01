use super::*;

/// An owner's device revokes bob, and the write is lost; then it revokes carol, and the read it
/// signs her revocation on sends bob's again, which lands, before her write is lost too. The
/// next read sends hers again. Both went through to the team's log, and the person is told so
/// once.
#[tokio::test]
async fn two_lost_revocations_to_one_log_that_go_through_are_told_once() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let bob = harness.member(&owner, "bob@example.com").await;
    let carol = harness.member(&owner, "carol@example.com").await;
    let team = workspace(&owner, "Team").await;
    for reader in [&bob, &carol] {
        owner
            .grant(team, reader.account(), Access::View)
            .await
            .unwrap();
    }
    let (relay, device) = relayed_device(&harness, &owner).await;
    device.checked_access(team).await.unwrap();
    let logged = owner.access_log(team).await.unwrap().len();

    let revoked = lose_first_write(&relay, device.grant(team, bob.account(), Access::None)).await;
    assert!(revoked.is_err(), "bob's revocation's answer never arrived");
    reconnect_through(&relay, &device, &owner).await;
    let to_carol = carol.account();
    let revoked = lose_write(
        &relay,
        move |ops| {
            ops.iter().any(|op| {
                matches!(
                    op,
                    be_block_protocol::Op::AppendLog(be_block_protocol::LogRecord::Grant {
                        account,
                        ..
                    }) if *account == to_carol
                )
            })
        },
        device.grant(team, carol.account(), Access::None),
    )
    .await;
    assert!(
        revoked.is_err(),
        "carol's revocation's answer never arrived"
    );
    assert_eq!(
        owner.access_log(team).await.unwrap().len(),
        logged + 1,
        "bob's revocation was not sent again before carol's"
    );
    reconnect_through(&relay, &device, &owner).await;
    device.checked_access(team).await.unwrap();
    assert_eq!(owner.access_log(team).await.unwrap().len(), logged + 2);
    assert_eq!(
        device.take_lowerings(),
        [crate::Lowering::WentThrough(team)],
        "two lowerings to one log were not told once"
    );
    drop(relay);
    harness.stop().await;
}
