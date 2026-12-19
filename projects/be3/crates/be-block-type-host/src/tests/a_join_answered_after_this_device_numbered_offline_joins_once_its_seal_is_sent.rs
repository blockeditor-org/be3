use be_type_example_counter::CounterContent;

use super::*;

/// A block the server holds no journal of, edited while its replica's join is on its way, numbers
/// the edit in this device's own order. Taken, the join would open the replica on that order and
/// the server's, starting at 0, would number the next edit under a number the replica holds
/// already, which it would drop as heard. The replica stays in its made-up session instead,
/// seals what it numbered, joins once a drain sent the seal, and its next edit is heard.
#[test]
fn a_join_answered_after_this_device_numbered_offline_joins_once_its_seal_is_sent() {
    with_relayed_test_types(async |peer, relay, shared, mut replicas| {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");

        // The server answers nothing for now: the replica opens early, its join still out.
        relay.hold_answers(true);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 2);
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "numbered the edit here",
            |_| {
                peer.sealed_journal(block).is_some_and(|journal| {
                    journal.entries.iter().any(|entry| entry.received.is_none())
                })
            },
        )
        .await;

        relay.hold_answers(false);
        // As the worker's loop does: what the replica seals goes in the outbox, a drain sends it,
        // and the replica joins once its block is sent (`created`).
        let joined = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while !replicas.joined_blocks().contains(&block) {
                let _ = peer.drain(|_| false).await;
                replicas.created((&peer, &shared));
                step(&peer, &shared, &mut replicas).await;
            }
        })
        .await;
        assert!(joined.is_ok(), "never joined once its seal was sent");
        let before = replicas.status(block).map_or(0, |status| status.taken);
        add_to_counter(&mut replicas, block, 7, 3);
        // Numbered, not only shown: an edit of its own it has not heard back shows all the same.
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "had the edit made after joining numbered",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken > before && status.journaled)
            },
        )
        .await;
        assert_eq!(
            counted(&peer, &shared, &mut replicas, block).await,
            5,
            "both edits count"
        );
        assert_eq!(
            replicas.entries_dropped(),
            0,
            "no entry came back under a number the replica held"
        );
    });
}
