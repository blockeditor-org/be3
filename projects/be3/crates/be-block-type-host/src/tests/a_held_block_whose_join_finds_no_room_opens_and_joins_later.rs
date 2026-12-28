use super::*;

/// The connection is in as many sessions as the server lets it be. A block this device holds opens
/// from what it holds, takes an edit, and joins once there is room.
#[test]
fn a_held_block_whose_join_finds_no_room_opens_and_joins_later() {
    use be_type_example_counter::CounterContent;
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        drop(replicas);
        let clock = be_block_client::Clock::manual();
        let mut replicas = Replicas::new(test_modules(clock.clone()).await);
        replicas.failing_joins = Some(|| {
            let code = be_block_protocol::ErrorCode::OverQuota;
            ClientError::Refused(code, "at most 1024 sessions".into())
        });
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens from what is held");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 3);
        add_to_counter(&mut replicas, block, 7, 4);
        replicas.failing_joins = None;
        joins_again_after(&peer, &shared, &mut replicas, &clock, 5).await;
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
