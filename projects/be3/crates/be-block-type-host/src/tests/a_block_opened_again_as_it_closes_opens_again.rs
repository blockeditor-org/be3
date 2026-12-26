use super::*;

/// Its replica was told to close, and goes: the block is wanted again meanwhile, so another
/// opens in its place, for an editor that attaches as the first closes too.
#[test]
fn a_block_opened_again_as_it_closes_opens_again() {
    use be_type_example_counter::CounterContent;
    with_test_types(async |peer, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let before = replicas.replica_op(block);

        replicas.close(block);
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, false)
            .await
            .expect("the block is open");
        replicas.attach(block, 8, true);
        heard_until(&peer, &shared, &mut replicas, "opened again", |replicas| {
            let now = replicas.replica_op(block);
            now.is_some() && now != before
        })
        .await;
        add_to_counter(&mut replicas, block, 8, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
