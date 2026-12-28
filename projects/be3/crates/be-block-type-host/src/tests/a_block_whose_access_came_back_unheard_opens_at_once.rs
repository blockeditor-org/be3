use super::*;

/// Connected, the server is asked whether the account may view a block before it is called gone:
/// what this device kept may be older than the answer.
#[test]
fn a_block_whose_access_came_back_unheard_opens_at_once() {
    use be_type_example_counter::CounterContent;
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = laptop
                .create::<CounterContent>(BlockParent::Root)
                .await
                .expect("the counter is made");
            laptop
                .save(block, &CounterContent::default(), None)
                .await
                .expect("the counter is published");
            laptop.remote_head(block).await.expect("the server answers");
            let summary = laptop.known_summary(block).expect("the block is known");
            peer.note(&[be_block_protocol::BlockSummary {
                access: be_block_graph::Access::None,
                changed: 0,
                ..summary
            }]);
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the counter opens");
            pump_until(&peer, &shared, &mut replicas, "opened", |replicas| {
                replicas.open_blocks().contains(&block)
            })
            .await;
        },
    );
}
