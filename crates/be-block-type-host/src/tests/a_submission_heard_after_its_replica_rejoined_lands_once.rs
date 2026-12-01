use super::*;

/// An editor adds 1, and the replica's submission of it is still on its way from the module
/// (held) when the replica rejoins its session: the opening that rejoin makes is given the edit
/// again and submits it under its own counter. The first submission, heard only after that, is
/// let go: sent too, the server would number the edit twice, which it cannot tell from two. The
/// editor then adds 10: the counter reads 11, not 12.
#[test]
fn a_submission_heard_after_its_replica_rejoined_lands_once() {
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
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        replicas.hold_calls(crate::replicas::HeldCall::Submit, 1);
        add_to_counter(&mut replicas, block, 7, 1);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "held the edit's submission",
            |replicas, _| replicas.held_calls() == 1,
        )
        .await;

        replicas.rejoin_block((&peer, &shared), block);
        assert!(replicas.joining(), "the replica rejoins");
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "rejoined, and the opening it made journaled the edit",
            |replicas, _| {
                !replicas.joining()
                    && replicas
                        .status(block)
                        .is_some_and(|status| status.taken >= 1 && status.journaled)
            },
        )
        .await;
        replicas.release_calls((&peer, &shared)).await;
        add_to_counter(&mut replicas, block, 7, 10);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "journaled the second edit",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 2 && status.journaled)
            },
        )
        .await;
        assert_eq!(
            counted(&peer, &shared, &mut replicas, block).await,
            11,
            "the edit landed once"
        );
        assert_eq!(
            heard_entries_of(&peer, block),
            2,
            "the order numbered each edit once"
        );
    });
}
