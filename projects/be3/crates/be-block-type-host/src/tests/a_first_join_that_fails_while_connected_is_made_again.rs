use super::*;

/// A block opens before its first join is answered, and the join then fails though the device
/// stays connected. The connection leaves the session it entered, whose lease it may hold. What is
/// typed goes on in this device's own session, and the join is made again until it succeeds, with no
/// reconnect.
#[test]
fn a_first_join_that_fails_while_connected_is_made_again() {
    with_relayed_test_types(|peer, relay, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        relay.hold_answers(true);
        let mut replicas = opened_early_after_a_crash(&peer, &shared, replicas, block).await;
        let clock = replicas.modules.clock().clone();
        assert!(replicas.joining(), "it opened before its join was answered");
        replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
        relay.hold_answers(false);
        join_failed(&peer, &shared, &mut replicas).await;
        assert_eq!(replicas.sessions_left, 1, "no replica takes part in it");
        replicas.failing_joins = None;
        joins_again_after(&peer, &shared, &mut replicas, &clock, 5).await;
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
        assert!(peer.is_attached());
    });
}
