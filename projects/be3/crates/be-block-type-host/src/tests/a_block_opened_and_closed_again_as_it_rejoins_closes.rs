use super::*;

/// The block is closed as the connection goes and wanted again before it joined. Opened again on
/// the session it joins, it stays, and closes when it is closed the next time, though its
/// resource was dropped by the first.
#[test]
fn a_block_opened_and_closed_again_as_it_rejoins_closes() {
    use be_type_example_counter::CounterContent;
    with_test_types(async |peer, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        add_to_counter(&mut replicas, block, 7, 4);
        submitted(&peer, &shared, &mut replicas, block).await;

        replicas.close(block);
        replicas.disconnected();
        replicas.reconnect((&peer, &shared));
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, false)
            .await
            .expect("the block is open");
        heard_until(&peer, &shared, &mut replicas, "opened again", |replicas| {
            replicas.is_open(block) && !replicas.joining()
        })
        .await;
        drain_all(&peer, &shared, &mut replicas, block).await;
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
        assert!(!replicas.joining());

        replicas.close(block);
        heard_until(&peer, &shared, &mut replicas, "closed", |replicas| {
            !replicas.is_open(block)
        })
        .await;
    });
}
