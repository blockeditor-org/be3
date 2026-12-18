use super::*;

/// A device keeps the head of each log it verified, and takes a later head only with a proof
/// that it extends the kept one. A server that serves the log shorter than that head (cut it),
/// or a push of the same length with other entries (forked it), is reported as a fork; a
/// longer log it cannot prove extends the head is a proof that does not check, `Tampered`; and
/// nothing of what it served is kept. Either is kept as the block's verdict, after which the
/// device holds the log, as if the server were unreachable for it.
#[tokio::test]
async fn a_log_the_server_cut_or_forked_is_reported_and_not_taken() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    for text in ["one", "two", "three"] {
        owner
            .append(
                chat,
                "test.app",
                text.as_bytes(),
                be_block_content::Along::default(),
            )
            .await
            .unwrap();
    }
    let kept = owner.read_log(chat, 0, 10).await.unwrap();
    assert_eq!(kept.head.size, 3);
    // Devices that kept the same head, each to catch the server at one thing.
    let cut = another(&harness, &owner).await;
    let longer = another(&harness, &owner).await;
    for device in [&cut, &longer] {
        assert_eq!(device.read_log(chat, 0, 10).await.unwrap().head, kept.head);
    }
    let past = owner.read_log(chat, 10, 5).await.unwrap();
    assert_eq!(
        (past.head, past.entries.len()),
        (kept.head, 0),
        "a read past the end is empty"
    );
    // A push told late, of a head as long as the kept one with other entries, is a fork too;
    // one whose proof does not tie its entries to the head it names is tampered with.
    let mut forked = kept.entries[2].entry.clone();
    forked.arrival += 1;
    let mut tree = be_block_keys::merkle::Tree::new();
    for logged in &kept.entries[..2] {
        tree.push(logged.entry.leaf());
    }
    tree.push(forked.leaf());
    let told = |proof: Vec<be_block_store::Hash>| be_block_protocol::Appended {
        organization: owner.organization(),
        block: chat,
        previous: 2,
        head: be_block_protocol::LogHead {
            size: 3,
            root: be_block_store::Hash::from_bytes(tree.root()),
        },
        entries: vec![forked.clone()],
        proof,
        consistency: Vec::new(),
    };
    let proof: Vec<be_block_store::Hash> = tree
        .range_proof(3, 2, 3)
        .into_iter()
        .map(be_block_store::Hash::from_bytes)
        .collect();
    assert!(
        matches!(
            owner.logged(told(Vec::new())).await,
            Err(ClientError::Tampered(_))
        ),
        "a push whose proof does not tie it to its head was taken for a fork or let pass"
    );
    assert_eq!(
        owner.log_fork(chat),
        None,
        "a push that proves nothing is no verdict"
    );
    assert!(
        matches!(owner.logged(told(proof.clone())).await, Err(ClientError::LogForked(block)) if block == chat),
        "a push of another head as long as the kept one was let pass"
    );
    assert!(
        matches!(owner.log_fork(chat), Some(fork) if fork.from == crate::HeadFrom::Server),
        "a log the server forked is kept as the block's verdict"
    );
    assert!(
        owner.logged(told(proof)).await.unwrap().is_empty(),
        "a held log takes no push"
    );
    // The server keeps only the first two entries, made anew.
    let rewrite = |count: usize| {
        let database = harness.database();
        be_server::log::forget(&database, owner.organization(), chat).unwrap();
        let entries = (0..count)
            .map(|index| be_block_protocol::NewEntry {
                id: Uuid::new_v4(),
                payload: format!("made up {index}").into_bytes(),
                signature: vec![1; 64],
            })
            .collect();
        be_server::log::append(
            &database,
            owner.organization(),
            chat,
            owner.account(),
            entries,
            be_block_commit::now_milliseconds(),
        )
        .unwrap();
    };
    rewrite(2);
    assert!(
        matches!(cut.read_log(chat, 0, 10).await, Err(ClientError::LogForked(block)) if block == chat),
        "a log cut short was taken"
    );
    rewrite(5);
    assert!(
        // Longer, it does not prove it extends the kept head: the server's proof does not check.
        matches!(
            longer.read_log(chat, 3, 10).await,
            Err(ClientError::Tampered(_))
        ),
        "a forked log was taken"
    );
    for device in [&owner, &cut, &longer] {
        assert_eq!(
            device.log_head(chat),
            Some(kept.head),
            "the head kept moved to one that does not extend it"
        );
        assert!(
            device.log_held(chat),
            "a device that caught the server holds the log"
        );
        // Held, a read answers what the device kept, as if offline.
        let read = device.read_log(chat, 0, 10).await.unwrap();
        assert_eq!(
            (read.head, read.entries.len(), read.proof_hashes),
            (kept.head, 3, 0)
        );
    }
    assert!(
        matches!(cut.log_fork(chat), Some(fork) if fork.from == crate::HeadFrom::Server),
        "a log the server cut is kept as the block's verdict"
    );
    // Nor does a held log take the server's word that an entry was redacted: what it kept stays.
    let redacted = be_block_protocol::Redacted {
        organization: owner.organization(),
        block: chat,
        seq: 0,
    };
    assert_eq!(owner.redacted(&redacted).await.unwrap(), None);
    assert!(
        owner.read_log(chat, 0, 1).await.unwrap().entries[0]
            .entry
            .payload
            .is_some(),
        "a held log let the server wipe what it kept"
    );
    harness.stop().await;
}
