use be_type_example_counter::CounterContent;

use super::*;

/// A counter is edited offline, and its device, updated before it is online again, holds the edit
/// in its own journal alone: the counter's type is other code (its module as wasm, where it ran
/// in process) that reads and writes the same formats. It replays that journal: the edit counts
/// once there and, once it is online, on the server, and nobody is told of a loss.
#[test]
fn a_build_of_the_same_formats_counts_what_was_edited_offline_before_it_once() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let block = peer
                .create::<CounterContent>(BlockParent::Root)
                .await
                .expect("the counter is made");
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the counter opens offline");
            replicas.pump((&peer, &shared)).await;
            replicas.attach(block, 7, true);
            // Its journal alone holds the edit: the device stops before it keeps it apart too.
            replicas.hold_kept_edits = true;
            add_to_counter(&mut replicas, block, 7, 2);
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "journaled the edit",
                |replicas| {
                    replicas.status(block).is_some_and(|status| {
                        status.taken >= 1 && status.journaled && !status.clean
                    })
                },
            )
            .await;

            COUNTER_IN_WASM.set(true);
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            COUNTER_IN_WASM.set(false);
            assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 2);
            assert_nothing_lost(&shared, &replicas, block);
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            rejoined_counting(&peer, &shared, &mut replicas, block, 2).await;
            assert_nothing_lost(&shared, &replicas, block);
        },
    );
}
