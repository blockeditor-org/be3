use super::*;

/// A block made offline has nothing to be reset to but a blank written here: closed without one, it
/// would be opened on the same damage again and again.
#[test]
fn a_head_that_does_not_open_before_the_server_has_the_block_is_reset_once() {
    with_test_types(|peer, shared, mut replicas| async move {
        peer.detach();
        let (block, damaged) = spoiled_head(&peer, |store, [_, chunk]| damage(store, chunk)).await;
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while !(replicas.status(block)).is_some_and(|status| status.undo.is_some()) {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        assert_ne!(peer.local_head(block), Some(damaged), "a blank is its head");
        let openings = replicas.openings.iter();
        assert_eq!(openings.filter(|(opened, ..)| *opened == block).count(), 2);
    });
}
