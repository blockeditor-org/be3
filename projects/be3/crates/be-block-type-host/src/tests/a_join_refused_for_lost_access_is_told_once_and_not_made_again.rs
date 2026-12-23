use super::*;

/// A rejoin times out, and the one made after it is refused as this account lost the block: the
/// person is told so, and the join is not made again, as it would be refused again.
#[test]
fn a_join_refused_for_lost_access_is_told_once_and_not_made_again() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
        replicas.rejoin_block((&peer, &shared), block);
        join_failed(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = Some(|| {
            ClientError::Refused(
                be_block_protocol::ErrorCode::PermissionDenied,
                "not viewable".into(),
            )
        });
        joins_again_after(&peer, &shared, &mut replicas, &clock, 5).await;
        join_failed(&peer, &shared, &mut replicas).await;
        for _ in 0..4 {
            clock.advance(std::time::Duration::from_secs(60));
            replicas.pump((&peer, &shared)).await;
            // The module's own wake, if it had one due, is heard before its count is.
            counted(&peer, &shared, &mut replicas, block).await;
            assert!(!replicas.joining());
        }
        let errors = shared.lock().unwrap().errors.clone();
        let refusals = errors.iter().filter(|error| error.contains("not viewable"));
        assert_eq!(refusals.count(), 1, "{errors:?}");
    });
}
