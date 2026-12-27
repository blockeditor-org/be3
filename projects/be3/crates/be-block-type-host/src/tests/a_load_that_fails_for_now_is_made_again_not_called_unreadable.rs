use super::*;

/// A server too busy to answer, or a store that cannot be read, says nothing of what the block
/// holds: its head is loaded again after a while, twice as long each time, and the block opens
/// once a load goes through.
#[test]
fn a_load_that_fails_for_now_is_made_again_not_called_unreadable() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = block(&peer).await;
        peer.save(block, &base(), None)
            .await
            .expect("the block is written");
        let fails: [fn() -> ClientError; 2] = [
            || ClientError::Refused(be_block_protocol::ErrorCode::SlowDown, "a test".into()),
            || {
                ClientError::Store(be_block_store::StoreError::Io(std::io::Error::other(
                    "a test",
                )))
            },
        ];
        replicas.failing_loads = Some(fails[0]);
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        for (wait, next) in [(5, Some(fails[1])), (10, None)] {
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "failed to load",
                |replicas| replicas.not_yet(block),
            )
            .await;
            let wait = std::time::Duration::from_secs(wait);
            assert_eq!(replicas.loads_at(), Some(clock.now() + wait));
            let status = replicas.status(block).expect("it is open");
            assert_eq!(status.unreadable, None);
            replicas.failing_loads = next;
            clock.advance(wait);
            replicas.load_due();
        }
        pump_until(&peer, &shared, &mut replicas, "loaded", |replicas| {
            (replicas.status(block)).is_some_and(|status| status.undo.is_some())
        })
        .await;
        assert_eq!(replicas.loads_at(), None);
    });
}
