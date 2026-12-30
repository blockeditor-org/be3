use super::*;

/// An edit goes to the server as its replica joins again: the server read the journal the join
/// answers before it numbered the edit, and the edit's answer is taken before its entry is heard.
/// The replica joins once more, on a journal that holds it, rather than have it numbered again.
#[test]
fn an_edit_numbered_after_a_joins_journal_was_read_lands_once() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let (paused, resume) = (Arc::default(), Arc::default());
        crate::replicas::pause_rejoin(block, Arc::clone(&paused), Arc::clone(&resume));
        replicas.reconnect((&peer, &shared));
        paused.notified().await;

        let before = last_submitted(&replicas, block);
        add_to_counter(&mut replicas, block, 7, 4);
        let numbered = |replicas: &Replicas<Quiet>| {
            replicas
                .submissions_of(block)
                .is_some_and(|(submitting, _, submitted)| submitting == 0 && submitted > before)
        };
        pump_until(&peer, &shared, &mut replicas, "had it numbered", numbered).await;
        resume.notify_one();
        pump_until(&peer, &shared, &mut replicas, "joined", |replicas| {
            !replicas.joining()
        })
        .await;

        replicas.seal_later(block, true);
        heard_until(&peer, &shared, &mut replicas, "sealed it", |replicas| {
            let clean = replicas.status(block).is_some_and(|status| status.clean);
            clean && !replicas.joining() && !replicas.ordering()
        })
        .await;
        assert_eq!(count_on_the_server(&peer, block).await, 7);
        assert_eq!(this_devices_order(&peer, block), Some(3));
    });
}
