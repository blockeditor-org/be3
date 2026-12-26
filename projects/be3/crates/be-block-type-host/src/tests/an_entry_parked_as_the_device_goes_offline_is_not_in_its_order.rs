use super::*;

/// Another device's edit is numbered while this device rejoins, and the connection drops before
/// its replica takes the join's answer, or that entry. This device's journal holds only what the
/// replica was told (`Open::hear`), so what is typed next is numbered as the replica's next
/// entry. Kept as it arrived, the entry left the replica a gap it waited on for good. Back
/// online, both edits are there once.
#[test]
fn an_entry_parked_as_the_device_goes_offline_is_not_in_its_order() {
    with_another_device(|peer, laptop, shared, mut replicas| async move {
        use be_type_example_counter::CounterContent;
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let laptop = Arc::new(laptop);
        let laptop_shared = Arc::new(Mutex::new(Quiet::default()));
        let mut laptops = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        laptops
            .open(
                (&laptop, &laptop_shared),
                block,
                CounterContent::CONTENT_TYPE,
                true,
            )
            .await
            .expect("the laptop opens the counter");
        while laptops.joining() {
            laptops.woken().await;
            laptops.pump((&laptop, &laptop_shared)).await;
        }
        laptops.attach(block, 9, true);

        replicas.hold_rejoins(true);
        replicas.rejoin_block((&peer, &shared), block);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "held the rejoin's answer",
            |replicas, _| replicas.rejoin_parked(block),
        )
        .await;
        add_to_counter(&mut laptops, block, 9, 4);
        submitted(&laptop, &laptop_shared, &mut laptops, block).await;
        // It leaves, so this device holds the lease once back, and merges.
        laptop
            .connection()
            .leave_session(block)
            .await
            .expect("the laptop leaves");
        heard_until(
            &peer,
            &shared,
            &mut replicas,
            "parked the laptop's edit",
            |replicas| replicas.entries_parked(block) == 1,
        )
        .await;
        assert_eq!(
            this_devices_order(&peer, block),
            replicas.heard_through_of(block),
            "this device's journal holds no entry the replica was not told"
        );

        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_through(&peer, &shared, &mut replicas, block, 3).await;
        assert_eq!(
            counted(&peer, &shared, &mut replicas, block).await,
            11,
            "the edit made offline is taken, without the laptop's"
        );

        replicas.hold_rejoins(false);
        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
    });
}
