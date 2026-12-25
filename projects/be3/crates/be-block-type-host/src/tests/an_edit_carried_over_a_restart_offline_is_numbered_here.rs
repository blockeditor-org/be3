use super::*;

/// Offline, an edit is on its way when its order restarts, so its replica carries it over and
/// submits it again. It never went to the server, so this device numbers it, and what is typed
/// after it.
#[test]
fn an_edit_carried_over_a_restart_offline_is_numbered_here() {
    with_test_types(|peer, shared, mut replicas| async move {
        peer.detach();
        carry_an_edit_never_sent_over_a_restart(&peer, &shared, &mut replicas).await;
    });
}
