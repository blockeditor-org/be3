use super::*;

/// Dave loses access while the entries this device made offline are being sent, their first
/// batch on its way. The rest are sealed again under a key he never gets before they are sent.
#[tokio::test]
async fn a_long_send_of_log_entries_ends_under_a_key_one_revoked_meanwhile_never_gets() {
    let harness = Harness::start().await;
    let revoked = revoked(&harness).await;
    let dave = harness.member(&revoked.admin, "dave@example.com").await;
    revoked
        .admin
        .grant(revoked.team, dave.account(), Access::View)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();
    let (relay, device) = relayed_device(&harness, &revoked.carol).await;
    let shared = device.sealing_key(revoked.note).await.unwrap();
    dave.refresh_keys(None).await.unwrap();
    assert!(dave.keys().has(shared));
    device.detach();
    for _ in 0..=crate::peer::log::ENTRIES_PER_SEND {
        let kept = device
            .append(
                revoked.note,
                "test.app",
                b"offline",
                be_block_content::Along::default(),
            )
            .await
            .unwrap();
        assert!(matches!(kept, Appended::Kept { .. }), "{kept:?}");
    }
    reconnect_through(&relay, &device, &revoked.carol).await;

    let mut appends = relay.count(|method, args| {
        method == be_block_protocol::server::__args::SERVER_WRITE
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerWriteArgs>(args)
                .is_some_and(|written| {
                    written
                        .ops
                        .iter()
                        .any(|op| matches!(op, be_block_protocol::Op::Append { .. }))
                })
    });
    let mut draining = std::pin::pin!(device.drain(|_| false));
    tokio::select! {
        biased;
        sent = appends.wait_for(|appends| *appends > 0) => {
            sent.unwrap();
        }
        drained = &mut draining => panic!("the drain ended before it sent an entry: {drained:?}"),
    }
    // The drain takes no step while the access changes and this device hears of it.
    revoked
        .admin
        .grant(revoked.team, dave.account(), Access::None)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();
    device.refresh_keys(None).await.unwrap();
    device.checked_access(revoked.team).await.unwrap();
    draining.await.unwrap();

    assert_eq!(device.pending().operations, 0);
    let page = revoked.admin.read_log(revoked.note, 0, 200).await.unwrap();
    let keys: Vec<Uuid> = page
        .entries
        .iter()
        .map(|read| be_block_store::sealed_key(read.entry.payload.as_ref().unwrap()).unwrap())
        .collect();
    assert_eq!(keys.len(), crate::peer::log::ENTRIES_PER_SEND + 1);
    assert_eq!(keys[0], shared, "the first batch was sent before");
    dave.refresh_keys(None).await.unwrap();
    assert!(
        !dave.keys().has(*keys.last().unwrap()),
        "an entry was sent under the key Dave holds after he lost access"
    );

    harness.stop().await;
}
