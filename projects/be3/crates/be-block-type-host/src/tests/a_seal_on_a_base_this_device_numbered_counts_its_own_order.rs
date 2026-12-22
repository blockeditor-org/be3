use super::*;

/// Past a seal of what this device numbered offline, its journal is empty at a number the server
/// gives another device's entry. A seal there (of new keys, say) with nothing more in it still
/// counts this device's order: taken as the server's, it would trim that entry from the server's
/// journal, and no commit would hold it.
#[test]
fn a_seal_on_a_base_this_device_numbered_counts_its_own_order() {
    with_test_types_on(be_block_client::Clock::manual(), |peer, _, _| async move {
        use be_block_protocol::JournalBase;
        let block = block(&peer).await;
        let tag = be_lib_parts::Hash::from_bytes([1; 32]);
        let base = |sequence| JournalBase {
            commit: peer.local_head(block),
            sequence,
            state: Vec::new(),
            parts: Vec::new(),
        };
        let sealed = |through| {
            crate::replicas::sealed_in(&peer, block, true, through, peer.first_run())
                .expect("the order has a name")
        };
        peer.rebase_journal(block, tag, peer.first_run(), base(1))
            .await
            .expect("the journal starts where the server's is");
        assert!(!sealed(1).offline, "the server numbered its base");
        let submission = be_block_session::Submission {
            id: be_block_session::OpId {
                origin: 9,
                counter: 1,
            },
            base: 1,
            barrier: false,
            payload: vec![1],
        };
        peer.submit(block, tag, submission, false)
            .await
            .expect("the entry is numbered");
        let own = peer.own_order(block);
        assert!(own.is_some(), "its first entry names this device's order");
        let counted = |through| {
            let sealed = sealed(through);
            sealed.offline.then_some(sealed.run.order)
        };
        assert_eq!(counted(2), own);
        peer.rebase_journal(block, tag, peer.first_run(), base(2))
            .await
            .expect("a seal trims the journal");
        assert_eq!(counted(2), own, "this device numbered its base");
    });
}
