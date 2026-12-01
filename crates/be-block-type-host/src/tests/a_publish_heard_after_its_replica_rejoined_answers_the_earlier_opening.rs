use super::*;

/// The replica rejoins its session, its answer held, and once it has sealed what the rejoin
/// asked it takes another edit, which it then seals on its own as it goes quiet. That publish is
/// still on its way from the module (held) when the rejoin opens the replica again, and fails
/// once heard: it is the earlier opening's, so the opening the rejoin made waits on no publish
/// of its own, and its status names no failure.
#[test]
fn a_publish_heard_after_its_replica_rejoined_answers_the_earlier_opening() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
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
        add_to_counter(&mut replicas, block, 7, 1);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "journaled the first edit",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 1 && status.journaled)
            },
        )
        .await;

        replicas.hold_rejoins(true);
        replicas.rejoin_block((&peer, &shared), block);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "sealed what the rejoin asked, its answer held",
            |replicas, _| {
                replicas.rejoin_parked(block)
                    && replicas.status(block).is_some_and(|status| status.clean)
            },
        )
        .await;
        add_to_counter(&mut replicas, block, 7, 2);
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
        replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
        clock.advance(std::time::Duration::from_millis(
            be_sdk_type_guest::QUIET_INTERVAL + 1_000,
        ));
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "held the seal it made going quiet",
            |replicas, _| replicas.held_calls() == 1,
        )
        .await;

        replicas.hold_rejoins(false);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "rejoined",
            |replicas, _| !replicas.joining(),
        )
        .await;
        replicas.failing_seals = 1;
        replicas.release_calls((&peer, &shared)).await;
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "answered the earlier opening's publish",
            |replicas, _| {
                replicas.failing_seals == 0
                    && replicas
                        .publishing_of(block)
                        .is_some_and(|(.., unanswered)| unanswered == 0)
            },
        )
        .await;
        let (publishing, error, _) = replicas.publishing_of(block).expect("the block is open");
        assert_eq!(publishing, 0, "this opening waits on no publish");
        assert_eq!(error, None, "nor shows the earlier one's failure");
    });
}
