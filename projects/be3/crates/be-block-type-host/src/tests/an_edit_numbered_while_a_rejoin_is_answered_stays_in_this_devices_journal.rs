use super::*;

/// A rejoin's answer says where the order was as the server took the join, and an edit made while
/// it is on its way is numbered after it. This device's journal keeps that entry past the answer
/// (`Open::hear_parked`), as its replica was told it: the connection then drops, and the next
/// edit is numbered after it. Without it the device numbered the edit a second time as the entry
/// the replica had applied, and the replica never took it nor sealed. Back online, the server's
/// head holds every edit once.
#[test]
fn an_edit_numbered_while_a_rejoin_is_answered_stays_in_this_devices_journal() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        replicas.hold_rejoins(true);
        replicas.rejoin_block((&peer, &shared), block);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "held the rejoin's answer",
            |replicas, _| replicas.rejoin_parked(block),
        )
        .await;
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_through(&peer, &shared, &mut replicas, block, 3).await;
        replicas.hold_rejoins(false);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "took the rejoin's answer",
            |replicas, _| !replicas.joining(),
        )
        .await;
        assert_eq!(
            this_devices_order(&peer, block),
            replicas.heard_through_of(block),
            "this device's journal reaches what the replica was told"
        );

        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_through(&peer, &shared, &mut replicas, block, 4).await;

        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
    });
}
