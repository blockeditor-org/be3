use super::*;

/// An owner's device revokes carol, answered, so the team's awaited row is kept; then the refs
/// refuse awaited rows, and the device revokes bob, whose answer is lost. The next read of the
/// log (it holds both revocations) cannot clear carol's awaited row, and answers bob's mark: the log's unsure row stays all the same (`Peer::answered`, `unsure_rows`),
/// so a device restarted on those refs still reads the log first rather than trust a row the
/// refs could not change.
#[tokio::test]
async fn an_owner_whose_refs_refuse_a_cleared_awaited_row_keeps_the_log_unsure_though_a_read_answers()
 {
    let lost = LostRevocation::losing_after(Lose::Cut, true).await;
    assert!(lost.tablet.keys().is_unsure(lost.team).is_some());
    lost.reconnect().await;
    lost.tablet.checked_access(lost.team).await.unwrap();
    assert!(
        lost.tablet.keys().is_unsure(lost.team).is_none(),
        "the read answered the mark"
    );

    let restarted = lost.restarted();
    assert!(
        restarted.keys().is_unsure(lost.team).is_some(),
        "the unsure row went while the awaited row could not be cleared"
    );
    drop(restarted);
    lost.stop().await;
}
