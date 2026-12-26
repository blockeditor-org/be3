use super::*;

/// A counter opened while the server is slow to answer its join shows early, on this device's
/// journal, which is well past its start: the edit made meanwhile is numbered after that, as the
/// replica's next. Opened on the head alone, the replica waited for the entries before it for
/// good, and never sealed nor joined. The join is then answered, and every edit counts once.
#[test]
fn an_edit_made_before_a_slow_join_is_answered_goes_on_from_this_devices_journal() {
    with_relayed_test_types(async |peer, relay, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        // Started again, the server answers nothing for now: the replica opens early.
        relay.hold_answers(true);
        let mut replicas = opened_early_after_a_crash(&peer, &shared, replicas, block).await;
        assert!(replicas.joining(), "it opened before its join was answered");
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_through(&peer, &shared, &mut replicas, block, 3).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 7);

        relay.hold_answers(false);
        joined_after_a_drain(&peer, &shared, &mut replicas, block).await;
        rejoined_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
