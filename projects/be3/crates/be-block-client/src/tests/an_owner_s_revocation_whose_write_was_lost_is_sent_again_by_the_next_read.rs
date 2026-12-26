use super::*;

/// An owner's device revokes a reader, and the write is lost before the server takes it: the
/// relay holds it, then cuts the connection. Connected again, the device's next save reads the
/// team's log, finds the revocation missing while it still follows the log, and sends it again
/// rather than judge by the log without it: the log holds the revocation, and the save gives the
/// scope a new epoch the revoked reader never gets.
#[tokio::test]
async fn an_owner_s_revocation_whose_write_was_lost_is_sent_again_by_the_next_read() {
    let lost = LostRevocation::losing(Lose::RequestCut).await;
    let epochs = lost.tablet.keys().keys_of(lost.team, KeyKind::Scope).len();
    lost.reconnect().await;
    assert!(
        lost.tablet
            .save(lost.note, &TextBlock::of("after"), lost.before)
            .await
            .unwrap()
            .published()
            .is_some()
    );
    assert_eq!(
        lost.logged_now().await,
        lost.logged + 1,
        "the revocation was not sent again"
    );
    assert!(lost.tablet.keys().is_unsure(lost.team).is_none());
    assert_eq!(
        lost.tablet.take_lowerings(),
        [crate::Lowering::WentThrough(lost.team)],
        "the revocation sent again was not told to have gone through"
    );
    assert_eq!(
        lost.tablet.keys().keys_of(lost.team, KeyKind::Scope).len(),
        epochs + 1,
        "the save gives the scope a new epoch"
    );
    assert!(
        !lost.bob_holds_the_head_s_key().await,
        "the save was sealed under a key the revoked reader holds"
    );
    lost.stop().await;
}
