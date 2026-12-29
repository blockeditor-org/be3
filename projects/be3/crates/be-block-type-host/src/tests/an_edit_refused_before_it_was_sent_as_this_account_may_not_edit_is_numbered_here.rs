use be_type_example_counter::CounterContent;

use super::*;

/// The server says this account may not edit the block as an edit is made ready to send (its key
/// is asked for, say): this device numbers the edit in its own order, as when the edit itself is
/// refused so, and nothing of it is told as failing.
#[test]
fn an_edit_refused_before_it_was_sent_as_this_account_may_not_edit_is_numbered_here() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock, |peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        replicas.failing_submit = Some(ClientError::Refused(
            be_block_protocol::ErrorCode::PermissionDenied,
            "not editable".into(),
        ));
        add_to_counter(&mut replicas, block, 7, 1);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "numbered the edit",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 1 && status.journaled)
            },
        )
        .await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 1);
        assert_eq!(shared.lock().unwrap().errors, [""; 0]);
    });
}
