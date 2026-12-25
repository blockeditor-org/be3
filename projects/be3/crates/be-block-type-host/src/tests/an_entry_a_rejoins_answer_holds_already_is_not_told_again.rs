use super::*;

/// Another device's edit is numbered before the server takes this device's rejoin, and reaches
/// this device while the join is on its way: the join's journal holds it, and the parked copy is
/// passed over.
#[test]
fn an_entry_a_rejoins_answer_holds_already_is_not_told_again() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            add_on_the_laptop(&Arc::new(laptop), block, &[4]).await;
            assert_eq!(
                this_devices_order(&peer, block),
                Some(2),
                "this device has not heard of it yet"
            );
            rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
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
