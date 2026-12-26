use be_type_example_counter::CounterContent;

use super::*;

/// A block opens while its join is on its way, which holds the lease meanwhile, and numbers an
/// edit made then in this device's own journal. Joining again on a connection just made, it
/// seals that edit before it takes the server's journal, which holds none of it.
#[test]
fn an_edit_numbered_here_as_a_block_joins_survives_a_rejoin() {
    with_relayed_test_types(async |peer, relay, shared, mut replicas| {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        relay.hold_answers(true);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 2);
        pump_until(&peer, &shared, &mut replicas, "numbered it", |replicas| {
            replicas
                .status(block)
                .is_some_and(|status| status.clean && status.taken > 0 && !status.holder)
        })
        .await;

        replicas.reconnect((&peer, &shared));
        relay.hold_answers(false);
        let joined = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while !replicas.joined_blocks().contains(&block) {
                let _ = peer.drain(|_| false).await;
                replicas.created((&peer, &shared));
                step(&peer, &shared, &mut replicas).await;
            }
        })
        .await;
        assert!(joined.is_ok(), "never joined");
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 2);
    });
}
