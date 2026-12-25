use super::*;

/// Offline, this device numbers 4 after the server's 2 and stops as in a crash before sealing it.
/// The laptop's 8 takes the same number in the server's order, and the laptop seals through it.
/// Opened connected, this device finds that seal of its journal's last number in the head, but the
/// seal holds the laptop's edit, not its own: taken for its own, the 4 would never be sealed.
#[test]
fn a_seal_of_what_the_server_numbered_past_here_leaves_this_devices_own_edits() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            use be_type_example_counter::CounterContent;
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas.disconnected();
            add_to_counter(&mut replicas, block, 7, 4);
            journaled_through(&peer, &shared, &mut replicas, block, 3).await;
            drop(replicas);
            // Its process is gone, and its lease with it.
            connection
                .leave_session(block)
                .await
                .expect("the server hears it left");

            let laptop = Arc::new(laptop);
            let quiet = Arc::new(Mutex::new(Quiet::default()));
            let mut laptops = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
            laptops
                .open((&laptop, &quiet), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the laptop opens the counter");
            pump_until(&laptop, &quiet, &mut laptops, "joined", |laptops| {
                !laptops.joining()
            })
            .await;
            laptops.attach(block, 9, true);
            add_to_counter(&mut laptops, block, 9, 8);
            let before = laptop.remote_head(block).await.expect("the server answers");
            journaled_counting(&laptop, &quiet, &mut laptops, block, 11).await;
            laptops.seal((&laptop, &quiet), block, false).await;
            pump_until(&laptop, &quiet, &mut laptops, "sealed", |laptops| {
                laptops
                    .status(block)
                    .is_some_and(|status| status.clean && status.head != before)
            })
            .await;
            drop(laptops);
            laptop
                .connection()
                .leave_session(block)
                .await
                .expect("the laptop leaves");

            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            let replicas = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            let sealed = peer.remote_head(block).await.expect("the server answers");
            replicas.heard_head((&peer, &shared), block, sealed.expect("the laptop's seal"));
            replicas.seal((&peer, &shared), block, false).await;
            rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
        },
    );
}
