use super::*;

/// The first join of a block this device holds nothing of times out while the device stays
/// connected. The block is to be opened again after 5 s, then 10 s, and no more once it opened. The
/// third time it fails its editors are told why, and it is tried on.
#[test]
fn a_block_with_nothing_here_whose_join_times_out_is_opened_again() {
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
            replicas.failing_joins = Some(|| ClientError::TimedOut("a test"));
            for (wait, told) in [(5, false), (10, false), (20, true), (40, true)] {
                let opened = replicas
                    .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                    .await;
                match told {
                    true => assert_eq!(opened, Err("a test timed out".to_owned())),
                    false => assert_eq!(opened, Ok(())),
                }
                assert!(!replicas.open_blocks().contains(&block));
                let wait = std::time::Duration::from_secs(wait);
                assert_eq!(replicas.opens_at(), Some(clock.now() + wait));
                assert_eq!(
                    replicas.take_openings_due((&peer, &shared)),
                    Vec::<Uuid>::new()
                );
                clock.advance(wait);
                assert_eq!(replicas.take_openings_due((&peer, &shared)), [block]);
            }
            replicas.failing_joins = None;
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the counter opens");
            assert!(replicas.open_blocks().contains(&block));
            assert_eq!(replicas.opens_at(), None);
        },
    );
}
