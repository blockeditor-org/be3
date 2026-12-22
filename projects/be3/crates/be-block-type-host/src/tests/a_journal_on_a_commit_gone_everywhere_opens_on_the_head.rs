use super::*;

/// The commit the block's journal rests on is nowhere to be found, and the head is another: the
/// block opens on its head, says the edits only the journal held are lost, and the edit this
/// device still keeps is made again there. No blank is written over it.
#[test]
fn a_journal_on_a_commit_gone_everywhere_opens_on_the_head() {
    use be_type_example_counter::CounterContent;
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        drop(replicas);
        let base = peer
            .sealed_journal(block)
            .and_then(|journal| journal.base.commit)
            .expect("the journal starts from the seal");
        // A write with no replica open: the journal stays on the seal under it.
        let saved = peer
            .save(block, &CounterContent::default(), Some(base))
            .await
            .expect("the block is written");
        assert!(matches!(saved, be_block_client::Saved::Published(_)));
        lose_everywhere(base.hash());

        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the counter opens again");
        pump_until(&peer, &shared, &mut replicas, "opened on the head", |replicas| {
            replicas.status(block).is_some_and(|status| {
                status.head.is_some_and(|head| head != base)
                    && status.undo.is_some_and(|undo| undo.lost_edits)
            })
        })
        .await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 2);
    });
}
