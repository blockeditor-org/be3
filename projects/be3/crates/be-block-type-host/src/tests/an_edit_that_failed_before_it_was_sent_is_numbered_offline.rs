use super::*;

/// An edit's submission fails before it is sent, and the device goes offline: the server cannot
/// hold it, so this device numbers it at once, and what is typed after it.
#[test]
fn an_edit_that_failed_before_it_was_sent_is_numbered_offline() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock, |peer, shared, mut replicas| async move {
        let block =
            edit_that_failed_before_it_was_sent(&peer, &shared, &mut replicas, full_disk()).await;
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 10);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "numbered both edits",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 2 && status.journaled)
            },
        )
        .await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 11);
    });
}
