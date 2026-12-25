use super::*;

/// Its close waits to hear of an edit the server numbered as the connection goes. Opened again on
/// the session it joins, it still closes: else an editor that asks for the
/// block later would wait for good.
#[test]
fn a_block_closing_as_the_connection_comes_back_closes() {
    with_test_types(async |peer, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        add_to_counter(&mut replicas, block, 7, 4);
        submitted(&peer, &shared, &mut replicas, block).await;

        replicas.close(block);
        replicas.disconnected();
        replicas.reconnect((&peer, &shared));
        heard_until(&peer, &shared, &mut replicas, "closed", |replicas| {
            !replicas.is_open(block)
        })
        .await;
        assert_eq!(shared.lock().unwrap().released, vec![block]);
    });
}
