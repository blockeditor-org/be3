use be_type_example_counter::CounterContent;

use super::*;

/// A replica that joins holds no lease, so it says it is clean once this device numbered its
/// edit. Given the lease as the device goes offline, it owes that edit's seal: taken for clean
/// still, it would join again, and lose the journal that alone holds the edit.
#[test]
fn a_replica_given_the_lease_is_clean_only_once_it_says_so_with_it() {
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

        replicas.disconnected();
        assert!(!replicas.settled(block), "it has yet to say what it owes");
        pump_until(&peer, &shared, &mut replicas, "sealed it", |replicas| {
            replicas.settled(block)
        })
        .await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 2);
    });
}
