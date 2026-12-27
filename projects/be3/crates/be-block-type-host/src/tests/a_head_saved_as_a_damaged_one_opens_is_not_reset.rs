use super::*;

/// The blank goes over the head found damaged and over nothing else: content another device saved
/// while that one was loading stays, and the block opens on it.
#[test]
fn a_head_saved_as_a_damaged_one_opens_is_not_reset() {
    with_test_types(|peer, shared, mut replicas| async move {
        let (block, damaged) = spoiled_head(&peer, |store, [_, chunk]| damage(store, chunk)).await;
        replicas.loads_held.send_replace(true);
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        let good = Sections::of(&["saved elsewhere"; 10]);
        let content = be_block_client::NewContent::of(&good, peer.organization());
        let saved = peer
            .force_update(block, Sections::CONTENT_TYPE, &content)
            .await;
        let Ok(be_block_client::Saved::Published(saved)) = saved else {
            panic!("the other write lands: {saved:?}");
        };
        assert_ne!(saved, damaged);
        replicas.loads_held.send_replace(false);
        while replicas
            .status(block)
            .is_none_or(|status| status.head == Some(damaged) || status.undo.is_none())
        {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        let head = peer.remote_head(block).await.expect("the server answers");
        assert_eq!(head, Some(saved));
        let status = replicas.status(block).expect("it is open");
        assert_eq!((status.head, status.unreadable), (Some(saved), None));
    });
}
