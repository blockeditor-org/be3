use super::*;

/// The host opens a block this account may not view, whose content this device never held, so
/// there is nothing to open. Once this device hears that the account may view it, it is due to be
/// opened again, with no reconnect.
#[test]
fn a_block_opened_without_access_opens_once_the_account_has_it() {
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
            let summary = laptop.known_summary(block).expect("the block is known");
            learn_access(&peer, &summary, be_block_graph::Access::None).await;
            let opened = replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await;
            assert_eq!(opened, Err(be_block_content::NOWHERE.to_owned()));
            assert!(!replicas.open_blocks().contains(&block));
            assert_eq!(
                replicas.take_openings_due((&peer, &shared)),
                Vec::<Uuid>::new()
            );
            assert_eq!(replicas.opens_at(), None);

            learn_access(&peer, &summary, summary.access).await;
            assert_eq!(replicas.take_openings_due((&peer, &shared)), [block]);
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the counter opens");
            assert!(replicas.open_blocks().contains(&block));
            replicas.created((&peer, &shared));
            assert_eq!(replicas.opens_at(), None);
        },
    );
}
