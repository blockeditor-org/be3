use super::*;

/// A replica hears of a seal of an order it is not in, so it sends and seals nothing until it is
/// opened again, but this account lost the block and the join is refused. What is typed
/// goes on in this device's own session, asking for no join, and once this device hears that the
/// account may view the block again it joins, with no reconnect.
#[test]
fn a_block_whose_access_comes_back_joins_again_without_reconnecting() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let summary = peer.known_summary(block).expect("the block is known");
        learn_access(&peer, &summary, be_block_graph::Access::None).await;
        replicas.failing_joins = Some(lost_access);
        let head = replicas.status(block).and_then(|status| status.head);
        let head = head.expect("the counter was sealed");
        replicas.heard(
            (&peer, &shared),
            &be_block_client::Event::Sealed {
                block,
                commit: head,
                through: 1,
                run: be_block_commit::Run::first(Uuid::nil()),
                head,
                on: None,
                state: None,
            },
        );
        pump_until(&peer, &shared, &mut replicas, "asked to join", |replicas| {
            replicas.joining()
        })
        .await;
        join_failed(&peer, &shared, &mut replicas).await;
        for _ in 0..4 {
            clock.advance(std::time::Duration::from_secs(60));
            replicas.pump((&peer, &shared)).await;
            replicas.created((&peer, &shared));
            // The module's own wake, if it had one due, is heard before its count is.
            counted(&peer, &shared, &mut replicas, block).await;
            assert!(!replicas.joining());
        }
        let errors = shared.lock().unwrap().errors.clone();
        let refusals = errors.iter().filter(|error| error.contains("not viewable"));
        assert_eq!(refusals.count(), 1, "{errors:?}");

        add_to_counter(&mut replicas, block, 7, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
        replicas.failing_joins = None;
        learn_access(&peer, &summary, summary.access).await;
        joined_after_a_drain(&peer, &shared, &mut replicas, block).await;
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
        assert!(peer.is_attached());
    });
}
