use super::*;

/// This device hears another's edit past a seal, stops as in a crash, reads the head that device
/// sealed since, and goes offline. A replica opened then starts on that head with none of this
/// device's journal, which rests on the seal before it, so this device's order starts there too:
/// numbered on from the journal passed over, an edit left the replica a gap it waited on.
#[test]
fn an_edit_made_offline_on_a_head_this_devices_journal_is_not_on_is_taken() {
    with_another_device(|peer, laptop, shared, mut replicas| async move {
        use be_type_example_counter::{Counter, CounterContent};
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        let laptop = Arc::new(laptop);
        let laptop_shared = Arc::new(Mutex::new(Quiet::default()));
        let mut laptops = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens");
        step_until_replicas(&peer, &shared, &mut replicas, "joined", |replicas, _| {
            replicas.joined_blocks().contains(&block)
        })
        .await;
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
        add_to_counter(&mut laptops, block, 9, 1);
        submitted(&laptop, &laptop_shared, &mut laptops, block).await;
        heard_until(
            &peer,
            &shared,
            &mut replicas,
            "heard the laptop's edit",
            |_| this_devices_order(&peer, block) == Some(1),
        )
        .await;

        // The process stops with nothing closed, and starts again.
        drop(replicas);
        laptop
            .update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(4)]))
            .await
            .expect("the laptop writes a head");
        peer.current(block).await.expect("this device reads it");
        // It leaves, so this device holds the lease once back, and merges.
        laptop
            .connection()
            .leave_session(block)
            .await
            .expect("the laptop leaves");
        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens offline");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_through(&peer, &shared, &mut replicas, block, 1).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 12);

        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoined_counting(&peer, &shared, &mut replicas, block, 13).await;
    });
}
