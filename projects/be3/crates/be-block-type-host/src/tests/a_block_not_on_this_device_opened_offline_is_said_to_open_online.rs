use super::*;

/// Offline, nothing is on its way that would open a block this device holds nothing of: its editors
/// are told that it opens once back online rather than left loading, and it is not tried meanwhile.
#[test]
fn a_block_not_on_this_device_opened_offline_is_said_to_open_online() {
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
            let known = laptop.known_summary(block).expect("the block is known");
            peer.detach();
            for _ in 0..2 {
                let opened = replicas
                    .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                    .await;
                assert_eq!(opened, Err(be_block_content::NOT_HERE_YET.to_owned()));
                assert_eq!(replicas.opens_at(), None);
                // Again with its head known and nothing of what it holds.
                peer.note(std::slice::from_ref(&known));
            }
        },
    );
}
