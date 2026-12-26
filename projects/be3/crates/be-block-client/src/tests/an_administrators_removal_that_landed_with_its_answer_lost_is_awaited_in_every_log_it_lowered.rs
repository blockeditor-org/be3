use super::*;

/// An administrator's device removes an administrator who can read a team, which lowers them in
/// both logs in one op, and the server takes the write but its answer is lost. The first read
/// that answers (the organization's, as the device connects again) shows it landed, which
/// settles it for both logs: each other log it lowered awaits it from then on, as when a
/// write's answer arrives, so a server that later serves that log without it is withheld
/// rather than taken for the log as it stands.
#[tokio::test]
async fn an_administrators_removal_that_landed_with_its_answer_lost_is_awaited_in_every_log_it_lowered()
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
    device.checked_organization().await.unwrap();

    // The server takes the removal; its answer is held, then the connection cut.
    let watching = std::sync::Arc::downgrade(&relay);
    let held = relay.held();
    let fired = std::sync::atomic::AtomicBool::new(false);
    let mut writes = relay.count(move |method, _| {
        let write = method == be_block_protocol::server::__args::SERVER_WRITE
            && !fired.swap(true, std::sync::atomic::Ordering::Relaxed);
        if write && let Some(relay) = watching.upgrade() {
            relay.hold_answers(true);
        }
        write
    });
    let (removed, ()) = tokio::join!(device.remove_member(bob.account()), async {
        let _ = writes.wait_for(|writes| *writes > 0).await;
        relay.held_beyond(held).await;
        relay.cut();
    });
    relay.hold_answers(false);
    assert!(removed.is_err(), "the removal's answer never arrived");
    assert!(
        owner
            .checked_organization()
            .await
            .unwrap()
            .unwrap()
            .member(bob.account().into_bytes())
            .is_none(),
        "the server took the removal"
    );

    reconnect_through(&relay, &device, &owner).await;
    device.checked_organization().await.unwrap();
    assert!(
        device.keys().is_unsure(organization).is_none(),
        "the organization's read settled the removal"
    );
    assert!(
        !device.keys().awaited(team).is_empty(),
        "the team's log, which the removal lowered too, does not await it"
    );
    device.checked_access(team).await.unwrap();
    assert!(
        device.keys().awaited(team).is_empty(),
        "the team's log, which holds it, still awaits it"
    );
    assert_eq!(
        device.take_lowerings(),
        [
            crate::Lowering::WentThrough(organization),
            crate::Lowering::WentThrough(team)
        ],
        "the removal was not told to have gone through, for each log"
    );
    drop(relay);
    harness.stop().await;
}
