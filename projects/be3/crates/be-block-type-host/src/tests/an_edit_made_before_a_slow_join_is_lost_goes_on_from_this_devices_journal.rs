use super::*;

/// As `an_edit_made_before_a_slow_join_is_answered_goes_on_from_this_devices_journal`, but the
/// connection drops before the join is answered: the replica goes on in its made-up session.
#[test]
fn an_edit_made_before_a_slow_join_is_lost_goes_on_from_this_devices_journal() {
    with_relayed_test_types(async |peer, relay, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        // Started again, the server answers nothing for now: the replica opens early.
        relay.hold_answers(true);
        let mut replicas = opened_early_after_a_crash(&peer, &shared, replicas, block).await;
        assert!(replicas.joining(), "it opened before its join was answered");
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_through(&peer, &shared, &mut replicas, block, 3).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 7);

        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
        relay.hold_answers(false);
        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
    });
}
