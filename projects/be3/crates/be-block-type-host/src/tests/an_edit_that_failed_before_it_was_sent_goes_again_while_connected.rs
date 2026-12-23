use super::*;

/// The device cannot write an edit's submission ahead (its disk is full, say), so it is never
/// sent. Still connected, nothing opens the replica again: the edit goes again on its timer, and
/// lands once with what is typed after it.
#[test]
fn an_edit_that_failed_before_it_was_sent_goes_again_while_connected() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block =
            edit_that_failed_before_it_was_sent(&peer, &shared, &mut replicas, full_disk()).await;
        assert_eq!(heard_entries_of(&peer, block), 0, "it never went");
        clock.advance(std::time::Duration::from_secs(5));
        add_to_counter(&mut replicas, block, 7, 10);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "had both edits numbered",
            |replicas, _| {
                heard_entries_of(&peer, block) == 2
                    && replicas
                        .status(block)
                        .is_some_and(|status| status.journaled)
            },
        )
        .await;
        assert!(peer.is_attached());
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 11);
    });
}
