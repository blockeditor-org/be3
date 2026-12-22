use super::*;

/// An administrator's device revokes carol's access to a team, and the server takes it; the
/// refs then refuse to clear the row that awaits it, so it is still awaited after a restart. A
/// removal of bob is refused as withheld while the server withholds the revocation: signing
/// bob's revocation needs the team's whole log. Served again, the device removes bob, which
/// lowers him in the organization's log and the team's in one op, and the server takes it with
/// its answer lost. Restarted, with the team's log withholding both lowerings, the read of the
/// organization's log shows the removal landed (`Peer::answered`): the team's log, which still
/// awaits carol's revocation and keeps the removal unsent, awaits both, kept in the refs, and
/// stays unsure until a read of it answers.
#[tokio::test]
async fn a_removal_a_read_of_another_log_shows_landed_joins_what_a_withheld_log_already_awaits() {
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
    owner
        .set_role(
            bob.account(),
            be_block_protocol::OrganizationRole::Administrator,
        )
        .await
        .unwrap();
    let organization = owner.organization();
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let relay = std::sync::Arc::new(be_block_fault_relay::Relay::start(
        harness
            .url
            .trim_start_matches("ws://")
            .parse()
            .expect("the server listens on an address"),
    ));
    // Restarted on the refs it kept, which are kept by the server's address: the relay's.
    let start = || async {
        Peer::connect(
            PeerConfig {
                url: relay.url(),
                ..harness.config(&owner, &refs)
            },
            store.clone(),
        )
        .await
        .unwrap()
    };
    let device = start().await;
    device.refresh_keys(None).await.unwrap();
    device.checked_access(team).await.unwrap();
    device.checked_organization().await.unwrap();

    device
        .grant(team, carol.account(), Access::None)
        .await
        .unwrap();
    let revoked = device.keys().awaited(team);
    assert_eq!(revoked.len(), 1, "the revocation is not awaited");
    let withheld = withhold_newest(&harness, organization, Some(team));
    assert!(
        matches!(device.remove_member(bob.account()).await, Err(ClientError::Withheld(log)) if log == team),
        "a removal signed a revocation on a log withholding an awaited lowering"
    );
    withheld.serve(&harness);

    // The read that signs bob's revocation holds carol's, but the refs keep it awaited.
    refs.refuse(refs::Table::Awaited, true);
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
    drop(device);
    refs.refuse(refs::Table::Awaited, false);

    // The team's log now serves neither lowering.
    let removal = withhold_newest(&harness, organization, Some(team));
    let revocation = withhold_newest(&harness, organization, Some(team));
    assert_eq!(
        std::collections::BTreeSet::from([revocation.hash()]),
        revoked
    );
    let awaited = std::collections::BTreeSet::from([revocation.hash(), removal.hash()]);

    let restarted = start().await;
    restarted.checked_organization().await.unwrap();
    assert!(
        restarted.keys().is_unsure(organization).is_none(),
        "the organization's read settled the removal"
    );
    assert_eq!(
        restarted.keys().awaited(team),
        awaited,
        "the team's log does not await both lowerings"
    );
    assert!(
        restarted.keys().is_unsure(team).is_some(),
        "the team's log was let go before a read of it answered"
    );
    assert_eq!(
        restarted.take_lowerings(),
        [
            crate::Lowering::WentThrough(organization),
            crate::Lowering::WentThrough(team)
        ],
        "the removal was not told to have gone through, for each log"
    );
    assert!(
        matches!(restarted.checked_access(team).await, Err(ClientError::Withheld(log)) if log == team),
        "a team log served without either lowering is taken"
    );
    drop(restarted);

    let again = start().await;
    assert_eq!(
        again.keys().awaited(team),
        awaited,
        "the refs do not keep both lowerings awaited"
    );
    assert!(again.keys().is_unsure(team).is_some());
    removal.serve(&harness);
    revocation.serve(&harness);
    again.checked_access(team).await.unwrap();
    assert!(again.keys().awaited(team).is_empty());
    assert!(again.keys().is_unsure(team).is_none());
    drop(again);
    let last = start().await;
    assert!(last.keys().awaited(team).is_empty());
    assert!(last.keys().is_unsure(team).is_none());
    drop(relay);
    harness.stop().await;
}
