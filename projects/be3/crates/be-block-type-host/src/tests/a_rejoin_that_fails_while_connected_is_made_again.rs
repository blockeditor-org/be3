use super::*;

/// An edit is on its way as the connection goes, so this device seals it. Connected again and that
/// sent, the device fails to join the block's session (a read times out, say) and stays connected,
/// so no reconnect comes: its replica
/// asks for the join again, each time after twice the wait, and once one succeeds the edit lands
/// once, with what was typed behind it. The next join to fail is made again after the shortest
/// wait.
#[test]
fn a_rejoin_that_fails_while_connected_is_made_again() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        add_to_counter(&mut replicas, block, 7, 4);
        pump_until(&peer, &shared, &mut replicas, "sent the edit", |replicas| {
            replicas
                .submissions_of(block)
                .is_some_and(|(submitting, ..)| submitting == 1)
        })
        .await;
        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 8);
        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
        replicas.reconnect((&peer, &shared));
        joins_once_sent(&peer, &shared, &mut replicas, block).await;
        join_failed(&peer, &shared, &mut replicas).await;
        for wait in [5, 10] {
            joins_again_after(&peer, &shared, &mut replicas, &clock, wait).await;
            join_failed(&peer, &shared, &mut replicas).await;
        }
        replicas.failing_joins = None;
        joins_again_after(&peer, &shared, &mut replicas, &clock, 20).await;
        joined(&peer, &shared, &mut replicas).await;
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
        drain_all(&peer, &shared, &mut replicas, block).await;

        replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
        replicas.rejoin_block((&peer, &shared), block);
        join_failed(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = None;
        joins_again_after(&peer, &shared, &mut replicas, &clock, 5).await;
        joined(&peer, &shared, &mut replicas).await;
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
    });
}
