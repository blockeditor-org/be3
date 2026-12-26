use super::*;

/// As `an_edit_numbered_while_a_rejoin_is_answered_stays_in_this_devices_journal`, but this
/// device stops as in a crash after the rejoin and starts again offline: it opens on the journal
/// that holds the edit, and numbers the next one after it.
#[test]
fn an_entry_numbered_while_a_rejoin_is_answered_is_there_after_a_restart() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
            add_to_counter(&mut replicas, block, 7, 4);
            journaled_through(&peer, &shared, &mut replicas, block, 3).await;
            take_the_rejoin(&peer, &shared, &mut replicas).await;

            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            add_to_counter(&mut replicas, block, 7, 8);
            journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
        },
    );
}
