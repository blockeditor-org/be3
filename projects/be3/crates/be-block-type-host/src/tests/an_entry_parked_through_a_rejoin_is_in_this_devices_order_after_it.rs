use super::*;

/// Another device's edit numbered after a rejoin was answered and before the replica took that
/// answer is told to the replica after it, and kept in this device's journal (`hear_parked`): an
/// edit made offline next is numbered after it.
#[test]
fn an_entry_parked_through_a_rejoin_is_in_this_devices_order_after_it() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
            add_on_the_laptop(&Arc::new(laptop), block, &[4]).await;
            heard_until(
                &peer,
                &shared,
                &mut replicas,
                "parked the laptop's edit",
                |replicas| replicas.entries_parked(block) == 1,
            )
            .await;
            take_the_rejoin(&peer, &shared, &mut replicas).await;
            assert_eq!(this_devices_order(&peer, block), Some(3));
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas.disconnected();
            add_to_counter(&mut replicas, block, 7, 8);
            journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
        },
    );
}
