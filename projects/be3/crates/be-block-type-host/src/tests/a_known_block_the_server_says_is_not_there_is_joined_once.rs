use super::*;

/// A block this device still knows, deleted or taken away elsewhere while it was offline, is
/// joined once as the device is back: the server's word lets go of what is known of it, which
/// would otherwise have it opened again at once, over and over. A join refused so while the server
/// still lists the block is made again after a while, and the block is not said to be nowhere.
#[test]
fn a_known_block_the_server_says_is_not_there_is_joined_once() {
    use be_type_example_counter::CounterContent;
    let clock = be_block_client::Clock::manual();
    with_another_device_on(
        clock.clone(),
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
            let there = laptop.known_summary(block).expect("the block is known");
            let gone = be_block_protocol::BlockSummary {
                id: Uuid::new_v4(),
                key: None,
                ..there.clone()
            };
            learn_access(&peer, &gone, gone.access).await;
            let opened = replicas
                .open(
                    (&peer, &shared),
                    gone.id,
                    CounterContent::CONTENT_TYPE,
                    true,
                )
                .await;
            assert_eq!(opened, Err(be_block_content::NOWHERE.to_owned()));
            assert_eq!(
                replicas.take_openings_due((&peer, &shared)),
                Vec::<Uuid>::new()
            );
            assert_eq!(replicas.opens_at(), None);

            learn_access(&peer, &there, there.access).await;
            replicas.failing_joins = Some(|| {
                ClientError::Refused(
                    be_block_protocol::ErrorCode::BlockNotFound,
                    "a test".to_owned(),
                )
            });
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("it has not given up");
            assert_eq!(
                replicas.take_openings_due((&peer, &shared)),
                Vec::<Uuid>::new()
            );
            let wait = std::time::Duration::from_secs(5);
            assert_eq!(replicas.opens_at(), Some(clock.now() + wait));
        },
    );
}
