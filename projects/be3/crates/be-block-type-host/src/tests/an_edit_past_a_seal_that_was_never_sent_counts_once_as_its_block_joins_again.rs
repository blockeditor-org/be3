use super::*;

/// The server numbers an edit past a seal that has yet to be sent as the connection goes. Offline, what the block
/// holds is sealed again, and then once more with an edit made there. Joined again before any of
/// them is sent, the block takes the server's order, which its seals hold already.
#[test]
fn an_edit_past_a_seal_that_was_never_sent_counts_once_as_its_block_joins_again() {
    with_test_types(|peer, shared, mut replicas| async move {
        use be_type_example_counter::CounterContent;
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            step(&peer, &shared, &mut replicas).await;
        }
        replicas.attach(block, 7, true);
        let on = |replicas: &Replicas<Quiet>| replicas.status(block).and_then(|it| it.head);
        add_to_counter(&mut replicas, block, 7, 1);
        journaled_counting(&peer, &shared, &mut replicas, block, 1).await;
        replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
        replicas.seal_later(block, true);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "seals the first",
            |replicas, _| replicas.held_calls() == 1,
        )
        .await;
        add_to_counter(&mut replicas, block, 7, 2);
        journaled_counting(&peer, &shared, &mut replicas, block, 3).await;

        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.release_calls((&peer, &shared)).await;
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "sealed the first",
            |replicas, _| on(replicas).is_some(),
        )
        .await;
        let first = on(&replicas);
        assert_eq!(peer.pending_commits(block).len(), 1, "the seal waits");
        replicas.disconnected();
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "sealed the second",
            |replicas, _| on(replicas) != first,
        )
        .await;
        let second = on(&replicas);
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
        replicas.seal_later(block, true);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "sealed the third",
            |replicas, _| on(replicas) != second,
        )
        .await;

        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        replicas.reconnect((&peer, &shared));
        while replicas.joining() {
            step(&peer, &shared, &mut replicas).await;
        }
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 7);
        drain_all(&peer, &shared, &mut replicas, block).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 7);
        assert_nothing_lost(&shared, &replicas, block);
    });
}
