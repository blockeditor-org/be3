use super::*;

/// The objects of a counter's head are nowhere to be found, and it opened for that as often as it may
/// while its join goes unanswered: another device may have replaced the head, so the counter is
/// unreadable but not gone for good. The join answers with the same head, and it is.
#[test]
fn a_head_missing_before_any_join_answered_is_gone_only_once_one_did() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let head = peer.held_head(block).expect("it was sealed");
        lose_everywhere(head.hash());
        drop(replicas);

        let clock = be_block_client::Clock::manual();
        let mut replicas = Replicas::new(test_modules(clock.clone()).await);
        replicas.joins_held.send_replace(true);
        replicas.opened_enough(block, head);
        let mut replicas = opened_early(&peer, &shared, &clock, replicas, block).await;
        let unreadable = |replicas: &Replicas<Quiet>| {
            let status = replicas.status(block)?;
            status.unreadable.is_some().then_some(status.gone)
        };
        pump_until(&peer, &shared, &mut replicas, "did not open", |replicas| {
            unreadable(replicas).is_some()
        })
        .await;
        assert!(replicas.joining(), "its join is still out");
        assert_eq!(unreadable(&replicas), Some(false));

        replicas.joins_held.send_replace(false);
        pump_until(&peer, &shared, &mut replicas, "was gone", |replicas| {
            unreadable(replicas) == Some(true)
        })
        .await;
    });
}
