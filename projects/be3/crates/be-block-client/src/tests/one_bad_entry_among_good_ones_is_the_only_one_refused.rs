use super::*;

/// Entries appended offline go in one append as the device drains, and the server refuses an
/// append whole: one entry it refuses (over the size limit) among good ones would refuse them
/// all. The batch goes again an entry at a time, so only the bad one is kept as refused and the
/// rest are logged in order.
#[tokio::test]
async fn one_bad_entry_among_good_ones_is_the_only_one_refused() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let online = harness.device(&owner, &refs, &store).await;
    online
        .append(
            chat,
            "test.app",
            b"zero",
            be_block_content::Along::default(),
        )
        .await
        .unwrap();
    drop(online);
    let append = |text: &'static str| {
        let (harness, owner, refs, store) = (&harness, &owner, &refs, &store);
        async move {
            let laptop = harness.offline(owner, refs, store);
            match laptop
                .append(
                    chat,
                    "test.app",
                    text.as_bytes(),
                    be_block_content::Along::default(),
                )
                .await
                .unwrap()
            {
                Appended::Kept { id } => id,
                appended => panic!("an entry made offline was not kept: {appended:?}"),
            }
        }
    };
    let first = append("one").await;
    // What a device checks before keeping it is the limit the server holds it to: an entry
    // over it reaches the outbox only as a device the server's limit has since changed for.
    // The device's refs, scoped as it scopes them while no peer holds them, take it past the
    // checks `append` makes.
    let bad = Uuid::new_v4();
    let kept = || {
        let scope = refs::Scope {
            server: harness.url.clone(),
            account: owner.account(),
            organization: owner.organization(),
        };
        refs.scope(scope).unwrap()
    };
    kept()
        .push(refs::Op::Append(refs::Appending {
            block: chat,
            id: bad,
            payload: vec![0; be_block_protocol::MAX_LOG_ENTRY_BYTES + 1],
            signature: vec![0; 64],
            announces: None,
            redacts: None,
        }))
        .unwrap();
    let last = append("two").await;

    let laptop = harness.device(&owner, &refs, &store).await;
    let drained = laptop.drain(|_| false).await.unwrap();
    let appended: Vec<Uuid> = drained
        .iter()
        .filter_map(|outcome| match outcome {
            Drained::Appended { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(
        appended,
        [first, last],
        "the good entries are logged, in order"
    );
    let refused: Vec<Uuid> = drained
        .iter()
        .filter_map(|outcome| match outcome {
            Drained::NotAppended { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(refused, [bad], "only the bad entry is refused");
    assert_eq!(laptop.pending().operations, 0);

    // It stays, the block it is of with it, until the person lets go of it: no timer discards it
    // while they may read the block, nor forgetting the block.
    let listed = |peer: &Peer<MemoryStore>| {
        let unsent = peer.unsent();
        unsent.iter().map(|unsent| unsent.entries).sum::<usize>()
    };
    let expired = |peer: &Peer<MemoryStore>| peer.expire_unsent(&peer.unsent()[0]).unwrap();
    assert!(expired(&laptop).is_empty());
    laptop.forget_cached(chat).unwrap();
    assert_eq!(listed(&laptop), 1);
    assert_eq!(
        laptop.unsent()[0].access,
        Some(be_block_graph::Access::Manage)
    );
    drop(laptop);
    kept().lose_access(chat).unwrap();
    let laptop = harness.device(&owner, &refs, &store).await;
    assert_eq!(listed(&laptop), 1);
    assert_eq!(expired(&laptop), [(chat, false)]);
    assert_eq!(listed(&laptop), 0);
    harness.stop().await;
}
