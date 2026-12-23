use super::*;

/// A replica's rejoin from its made-up session fails after the server numbered another device's
/// edit, which was parked for it. The replica stays in its made-up session, whose order does not
/// hold that edit: neither it nor this device's journal takes it, and the next edit is numbered
/// as the replica's next.
#[test]
fn a_made_up_session_whose_rejoin_failed_takes_only_its_own_order() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas.disconnected();
            journaled_counting(&peer, &shared, &mut replicas, block, 3).await;
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            // Sent, so the replica rejoins from its made-up session with nothing waiting.
            replicas.seal((&peer, &shared), block, false).await;
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "sealed what the order held",
                |replicas| replicas.settled(block),
            )
            .await;
            drain_all(&peer, &shared, &mut replicas, block).await;
            rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
            add_on_the_laptop(&Arc::new(laptop), block, &[8]).await;
            heard_until(
                &peer,
                &shared,
                &mut replicas,
                "parked the laptop's edit",
                |replicas| replicas.entries_parked(block) == 1,
            )
            .await;
            replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
            take_the_rejoin(&peer, &shared, &mut replicas).await;
            replicas.failing_joins = None;
            assert_eq!(replicas.entries_parked(block), 0);
            add_to_counter(&mut replicas, block, 7, 4);
            journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
            rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
        },
    );
}
