use super::*;

/// This device read of a block another device made before that device published any of it, and its
/// first join then fails while it stays connected. The block may hold more by now, so it is not
/// opened as an empty one: it is to be opened again, and shows what it holds once a join succeeds.
#[test]
fn a_block_known_without_a_head_whose_join_fails_is_not_shown_empty() {
    use be_type_example_counter::CounterContent;
    let clock = be_block_client::Clock::manual();
    with_another_device_on(
        clock.clone(),
        |peer, laptop, shared, mut replicas| async move {
            let laptop = Arc::new(laptop);
            let block = laptop
                .create::<CounterContent>(BlockParent::Root)
                .await
                .expect("the counter is made");
            let head = peer.remote_head(block).await.expect("the server answers");
            assert_eq!(head, None);
            add_on_the_laptop(&laptop, block, &[4]).await;

            replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("it has not given up");
            assert!(!replicas.open_blocks().contains(&block));
            let wait = std::time::Duration::from_secs(5);
            assert_eq!(replicas.opens_at(), Some(clock.now() + wait));

            replicas.failing_joins = None;
            clock.advance(wait);
            assert_eq!(replicas.take_openings_due((&peer, &shared)), [block]);
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the counter opens");
            assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 4);
        },
    );
}
