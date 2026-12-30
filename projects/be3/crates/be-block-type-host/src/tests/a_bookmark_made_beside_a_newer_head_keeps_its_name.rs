use futures_util::FutureExt as _;

use super::*;

/// Another device saves the block just before a bookmark of it is: the server refuses the bookmark
/// for the newer head, and the one made on that goes by the name too.
#[test]
fn a_bookmark_made_beside_a_newer_head_keeps_its_name() {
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

        let head = peer.remote_head(block).await.expect("the head is read");
        let mut beside = CounterContent::default();
        beside.apply(&be_type_example_counter::Counter::add(10));
        let saved = peer.save(block, &beside, head).await;
        assert!(saved.expect("it is saved").published().is_some());
        let mut kept = std::pin::pin!(replicas.bookmark(block, "Kept"));
        let kept = loop {
            if let Some(kept) = kept.as_mut().now_or_never() {
                break kept;
            }
            step(&peer, &shared, &mut replicas).await;
        };
        assert!(kept);
        let mut names = Vec::new();
        for entry in peer.history(block).await.expect("history is listed") {
            let commit = peer.load_reached(entry.commit).await.expect("it is there");
            if let be_block_commit::CommitKind::Bookmark(name) = commit.kind {
                names.push(name);
            }
        }
        assert_eq!(names, ["Kept"]);
    });
}
