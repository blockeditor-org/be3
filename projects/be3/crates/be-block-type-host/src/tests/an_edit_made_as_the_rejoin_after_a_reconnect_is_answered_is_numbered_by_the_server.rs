use super::*;

use be_type_example_counter::CounterContent;

/// A device that lost its connection is online from the moment it has another, and its replica
/// numbers its own edits only until its session answers the rejoin: one made then is numbered by
/// the server, not on this device as offline.
#[test]
fn an_edit_made_as_the_rejoin_after_a_reconnect_is_answered_is_numbered_by_the_server() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens");
        step_until_replicas(&peer, &shared, &mut replicas, "opened", |replicas, _| {
            replicas.status(block).is_some() && !replicas.joining()
        })
        .await;
        let (connection, token) = (peer.connection(), peer.token());

        peer.detach();
        replicas.disconnected();
        assert!(!peer.is_attached(), "a lost connection is offline");

        peer.attach(connection, token)
            .await
            .expect("the device connects again");
        assert!(peer.is_attached(), "a connection back is online");
        replicas.reconnect((&peer, &shared));
        step_until_replicas(&peer, &shared, &mut replicas, "rejoined", |replicas, _| {
            !replicas.joining()
        })
        .await;

        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 2);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "heard the edit",
            |replicas, _| replicas.heard_through_of(block).is_some(),
        )
        .await;
        let journal = peer
            .local_journal(block)
            .expect("the journal reads")
            .expect("the edit is journaled");
        assert!(
            !journal.entries.is_empty()
                && journal.entries.iter().all(|entry| entry.received.is_some()),
            "the edit was numbered on this device, as offline"
        );
    });
}
