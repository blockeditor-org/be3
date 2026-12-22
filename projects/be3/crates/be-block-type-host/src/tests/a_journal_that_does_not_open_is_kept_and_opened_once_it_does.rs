use super::*;

/// This device numbered an edit offline, and its journal, the edit's only copy, does not open for
/// now: the key it is sealed under is not here. The block waits for its key as any locked one
/// does and leaves the journal as it is, and once the journal opens the edit is there.
#[test]
fn a_journal_that_does_not_open_is_kept_and_opened_once_it_does() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            use be_type_example_counter::CounterContent;
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
            let (connection, token) = (peer.connection(), peer.token());
            peer.detach();
            replicas.disconnected();
            add_to_counter(&mut replicas, block, 7, 4);
            journaled_through(&peer, &shared, &mut replicas, block, 3).await;
            drop(replicas);

            let kept = peer.sealed_journal(block).expect("the journal is kept");
            let missing = Uuid::from_u128(0x6b6579);
            let mut unreadable = kept.clone();
            unreadable.base.state = be_block_store::Vault::new(MemoryStore::new(), {
                let keys = be_block_store::Keyring::new();
                keys.insert(
                    missing,
                    be_block_store::ContentKey::from_bytes([3; 32]),
                    Uuid::nil(),
                );
                keys
            })
            .seal(missing, b"state")
            .expect("the state seals");
            peer.keep_journal(block, &unreadable)
                .expect("the journal is written");
            let mut replicas = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
            replicas
                .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
                .await
                .expect("the block waits for its key");
            assert!(
                !replicas.is_open(block),
                "nothing opens without the journal"
            );
            assert_eq!(
                peer.sealed_journal(block).map(|journal| journal.entries),
                Some(kept.entries.clone()),
                "the journal is left as it is"
            );

            peer.keep_journal(block, &kept)
                .expect("the journal is written");
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            rejoined_counting(&peer, &shared, &mut replicas, block, 7).await;
        },
    );
}
