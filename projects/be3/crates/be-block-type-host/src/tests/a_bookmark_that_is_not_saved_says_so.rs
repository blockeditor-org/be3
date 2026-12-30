use futures_util::FutureExt as _;

use super::*;

/// The bookmark a restore asks for before it replaces anything is not saved, as a full disk has it:
/// it is answered as not kept. The next one is.
#[test]
fn a_bookmark_that_is_not_saved_says_so() {
    with_test_types(|peer, shared, mut replicas| async move {
        use be_type_example_counter::CounterContent;
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        add_to_counter(&mut replicas, block, 7, 1);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "journaled the edit",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 1 && status.journaled)
            },
        )
        .await;

        replicas.failing_seals = 1;
        for saved in [false, true] {
            let mut kept = std::pin::pin!(replicas.bookmark(block, "Kept"));
            let kept = loop {
                if let Some(kept) = kept.as_mut().now_or_never() {
                    break kept;
                }
                step(&peer, &shared, &mut replicas).await;
            };
            assert_eq!(kept, saved);
        }
    });
}
