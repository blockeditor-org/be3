use super::*;

/// What this device kept of its access to a block may be out of date by a start: while the device
/// first connects the block goes on loading, and only once that ended without word is it called
/// gone.
#[test]
fn a_block_out_of_reach_when_last_heard_of_loads_until_the_first_connect_ends() {
    use be_type_example_counter::CounterContent;
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = laptop
                .create::<CounterContent>(BlockParent::Root)
                .await
                .expect("the counter is made");
            laptop
                .save(block, &CounterContent::default(), None)
                .await
                .expect("the counter is published");
            laptop.remote_head(block).await.expect("the server answers");
            let summary = laptop.known_summary(block).expect("the block is known");
            learn_access(&peer, &summary, be_block_graph::Access::None).await;
            peer.detach();
            shared.lock().unwrap().connecting = true;
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("nothing is said of it yet");
            assert_eq!(
                replicas.take_openings_due((&peer, &shared)),
                Vec::<Uuid>::new()
            );

            shared.lock().unwrap().connecting = false;
            assert_eq!(replicas.take_openings_due((&peer, &shared)), [block]);
            let opened = replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await;
            assert_eq!(opened, Err(be_block_content::NOWHERE.to_owned()));
        },
    );
}
