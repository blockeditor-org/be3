use super::*;

/// A rejoin fails for a key this device does not hold. It is not made again on a timer, which
/// no key comes by, but once keys arrive, with an edit no seal holds yet.
#[test]
fn a_rejoin_that_finds_its_block_locked_is_made_again_once_keys_arrive() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = Some(|| ClientError::Locked(Uuid::nil()));
        replicas.rejoin_block((&peer, &shared), block);
        join_failed(&peer, &shared, &mut replicas).await;
        assert!(shared.lock().unwrap().locked.contains(&block));
        for _ in 0..4 {
            clock.advance(std::time::Duration::from_secs(60));
            replicas.pump((&peer, &shared)).await;
            counted(&peer, &shared, &mut replicas, block).await;
            assert!(!replicas.joining());
        }
        assert_eq!(shared.lock().unwrap().errors, Vec::<String>::new());

        add_to_counter(&mut replicas, block, 7, 4);
        replicas.failing_joins = None;
        assert!(replicas.unlock((&peer, &shared)).await.is_empty());
        assert!(!shared.lock().unwrap().locked.contains(&block));
        assert!(replicas.joining(), "keys arrived, so it joins again");
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
