use super::*;

/// An owner's device revokes a reader, and the write is dropped while the relay holds it, so the
/// server never takes it; the device restarts from what it kept, as after the app quit, with only
/// the team's unsure row to go on. That row keeps the revocation: once connected, the next save
/// reads the log, sends the revocation again, and seals under a new epoch the reader never gets.
#[tokio::test]
async fn an_owner_s_revocation_whose_write_was_lost_is_sent_again_after_a_restart() {
    let lost = LostRevocation::losing(Lose::RequestDropped).await;
    let epochs = lost.tablet.keys().keys_of(lost.team, KeyKind::Scope).len();
    assert!(lost.tablet.keys().is_unsure(lost.team).is_some());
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
        "the revocation was not sent again after the restart"
    );
    assert_eq!(
        lost.tablet.keys().keys_of(lost.team, KeyKind::Scope).len(),
        epochs + 1
    );
    assert!(
        !lost.bob_holds_the_head_s_key().await,
        "the save was sealed under a key the revoked reader holds"
    );
    lost.stop().await;
}
