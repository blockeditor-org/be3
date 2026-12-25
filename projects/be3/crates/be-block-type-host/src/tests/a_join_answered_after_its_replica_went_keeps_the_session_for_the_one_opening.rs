use super::*;

/// A replica goes to be opened again while it rejoins, and the server's answer to that rejoin
/// comes as the one in its place is opening. The connection is in the session once for both, so
/// the answer nobody waits for does not take it out: what is typed next reaches the server.
#[test]
fn a_join_answered_after_its_replica_went_keeps_the_session_for_the_one_opening() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let (paused, resume) = (Arc::default(), Arc::default());
        crate::replicas::pause_rejoin(block, Arc::clone(&paused), Arc::clone(&resume));
        replicas.reopen(block);
        replicas.reconnect((&peer, &shared));
        paused.notified().await;
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "opened again in its place",
            |replicas| replicas.is_opening(block),
        )
        .await;
        resume.notify_one();
        heard_until(
            &peer,
            &shared,
            &mut replicas,
            "opened on its own join",
            |replicas| replicas.is_open(block) && !replicas.is_opening(block),
        )
        .await;

        add_to_counter(&mut replicas, block, 7, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
