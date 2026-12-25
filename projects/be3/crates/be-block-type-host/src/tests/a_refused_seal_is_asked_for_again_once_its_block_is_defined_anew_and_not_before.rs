use super::*;

/// The metadata this device knows of a block is a waiting seal's while one waits, and the
/// server's again once it is taken back. A seal asked for meanwhile and refused is not asked for
/// again for that, only as the block is given another name.
#[test]
fn a_refused_seal_is_asked_for_again_once_its_block_is_defined_anew_and_not_before() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let known = |peer: &Peer<MemoryStore>| peer.known_summary(block).unwrap().metadata;
        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        let kept = peer.pending_commits(block);
        let [seal] = kept[..] else {
            panic!("one seal waits: {kept:?}");
        };
        peer.summary(block).await.unwrap();
        let sealed = known(&peer);
        replicas.refuse_a_seal(&peer, block);

        let refused = Err(ClientError::Refused(
            be_block_protocol::ErrorCode::InvalidRequest,
            "a test".to_owned(),
        ));
        assert!(peer.take_back_refused(block, seal, &refused).unwrap());
        peer.set_parent(block, BlockParent::Detached).await.unwrap();
        peer.summary(block).await.unwrap();
        assert!(known(&peer) != sealed, "the seal's is still known");
        replicas.described_anew((&peer, &shared));
        assert!(!replicas.joining(), "it would seal the same again");

        peer.define(block, |metadata| {
            metadata.insert(&be_block_content::NAME, &"Another".to_owned())
        })
        .await
        .unwrap();
        replicas.described_anew((&peer, &shared));
        assert!(replicas.joining(), "the server may take it now");
    });
}
