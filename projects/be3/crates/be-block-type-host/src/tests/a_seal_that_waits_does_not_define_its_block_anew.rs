use super::*;

/// The metadata this device knows of a block is a waiting seal's while one waits, and the
/// server's again once it is taken back. A replica whose seal the server refused would take that
/// for a new name, and seal the same again.
#[test]
fn a_seal_that_waits_does_not_define_its_block_anew() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let known = |peer: &Peer<MemoryStore>| peer.known_summary(block).unwrap().metadata;
        let (metadata, defined) = (known(&peer), crate::replicas::defined(&peer, block));
        assert!(defined.is_some());

        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        assert_eq!(peer.pending_commits(block).len(), 1, "one seal waits");
        peer.summary(block).await.unwrap();
        assert_ne!(known(&peer), metadata, "the seal's is known");
        assert_eq!(crate::replicas::defined(&peer, block), defined);
    });
}
