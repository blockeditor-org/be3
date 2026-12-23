use super::*;

/// This account loses edit access to a counter while its replica rejoins, on a seal made offline
/// that the outbox still held: the drain sets the seal aside before the join is answered. The
/// replica opens on what the server holds, not on the seal set aside.
#[test]
fn a_replica_whose_offline_seal_is_set_aside_as_it_rejoins_opens_on_the_servers_head() {
    with_test_types(|peer, shared, mut replicas| async move {
        use be_type_example_counter::{Counter, CounterContent};
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        peer.update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(1)]))
            .await
            .expect("the counter is published");
        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens offline");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 2);
        journaled_through(&peer, &shared, &mut replicas, block, 1).await;
        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        assert_ne!(peer.pending_commits(block), [], "the edit is sealed");

        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
        peer.move_to_unsent(block, None)
            .expect("the seal is set aside");
        take_the_rejoin(&peer, &shared, &mut replicas).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 1);
    });
}
