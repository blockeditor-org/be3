use be_block_graph::Access;

use super::*;
use be_block_session::Membership;

/// One account attacks another's block with what it can learn of it: its id and the hashes of its
/// objects. Nothing it does tells it anything, reaches the owner's connections, or changes the
/// block.
#[tokio::test]
async fn another_account_cannot_reach_a_block_by_its_id_or_its_objects_by_their_hashes() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let account = owner.id();
    owner.personal().await;
    let author = Author::new(account);
    let block = owner.create_block(BlockParent::Root).await;
    let (commit, chunks) = author.compose(b"the owner's words\n", 1_000, None);
    let published = owner
        .publish(&author, block, commit, chunks.clone(), None, 1_000)
        .await;
    assert!(
        matches!(
            published,
            Ok(be_block_protocol::PublishOutcome::Published(_))
        ),
        "{published:?}"
    );
    let (unheld, loose) = author.compose(b"uploaded, never published\n", 2_000, Some(commit));
    owner
        .upload(&author.store, &author.objects_of(unheld, &loose))
        .await;
    owner.follow(block).await;
    let (_, session) = owner.join_session(block).await;
    let before = owner.read_block(block).await;
    owner.round_trip().await;
    owner.notifications.clear();

    // In an organization of its own, the owner's block is not there.
    let mut attacker = harness.member("attacker@example.com").await;
    let elsewhere = attacker.organization("elsewhere").await;
    let read = attacker.try_read_block(block).await;
    assert!(refused_as(&read, ErrorCode::BlockNotFound), "{read:?}");
    let contents = attacker
        .call(|peer| {
            peer.read::<be_block_protocol::Contents>(be_block_protocol::Query::Blocks {
                blocks: vec![block],
                contents: true,
                held: Vec::new(),
            })
        })
        .await;
    assert!(
        refused_as(&contents, ErrorCode::BlockNotFound),
        "{contents:?}"
    );
    let joined = attacker.try_join(block).await;
    assert!(refused_as(&joined, ErrorCode::BlockNotFound), "{joined:?}");

    // A hash it never uploaded is missing to it, and is not its to hold, publish or read.
    let mut hashes = author.objects_of(commit, &chunks);
    hashes.extend(author.objects_of(unheld, &loose));
    // Asking to upload what the server already holds is not having it, even with every length
    // right: each is asked for, as missing to the attacker; nor is asking for an object its
    // uploader has not used yet.
    let known: Vec<Vec<u8>> = hashes
        .iter()
        .map(|hash| author.store.get(*hash).unwrap().unwrap())
        .collect();
    let missing = attacker.missing(&known).await;
    assert_eq!(missing.as_ref().ok(), Some(&hashes), "{missing:?}");
    let decoy = attacker.create_block(BlockParent::Root).await;
    let held = attacker
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::HoldObjects {
                block: decoy,
                objects: hashes.clone(),
                hold: Hold::Lasting,
            })
        })
        .await;
    assert!(refused_as(&held, ErrorCode::ObjectNotFound), "{held:?}");
    let stolen = attacker
        .call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                block: decoy,
                expected: None,
                commit: Some(be_block_protocol::NewCommit {
                    id: commit,
                    parents: Vec::new(),
                    held: objects_change(&[], chunks.clone()),
                    whole: false,
                    time: 1_000,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await;
    assert!(refused_as(&stolen, ErrorCode::ObjectNotFound), "{stolen:?}");
    for hash in &hashes {
        let read = attacker.download(*hash).await;
        assert!(
            matches!(read, Ok(None)),
            "the attacker read {hash}: {read:?}"
        );
    }
    let contents = attacker
        .call(|peer| {
            peer.read::<be_block_protocol::Contents>(be_block_protocol::Query::Blocks {
                blocks: vec![decoy],
                contents: true,
                held: Vec::new(),
            })
        })
        .await;
    assert!(
        matches!(&contents, Ok(contents) if contents.objects.is_empty()),
        "{contents:?}"
    );

    // A block with the owner's id in the attacker's organization is a block of its own: its
    // readers and session are not the owner's.
    let copy = attacker.read_block(decoy).await;
    let key = Uuid::new_v4();
    attacker
        .create_keyed(
            block,
            BlockParent::Root,
            key,
            KeySet {
                keys: vec![row(key, block, KeyKind::Data)],
                wrapped: Vec::new(),
            },
        )
        .await;
    attacker.follow(block).await;
    let (impostor, in_copy) = attacker.join_session(block).await;
    assert_eq!(
        in_copy.clients(),
        vec![impostor],
        "the attacker joined the owner's session"
    );
    let forged = Author::new(copy.author.unwrap());
    let (fake, fake_chunks) = forged.compose(b"forged\n", 3_000, None);
    let response = attacker
        .publish(&forged, block, fake, fake_chunks, None, 3_000)
        .await;
    assert!(
        matches!(
            response,
            Ok(be_block_protocol::PublishOutcome::Published(_))
        ),
        "{response:?}"
    );
    let relayed = attacker.relay(block, None, b"forged edit".to_vec()).await;
    assert!(matches!(relayed, Ok(())), "{relayed:?}");
    let deleted = attacker
        .move_keyed(block, BlockParent::Detached, KeySet::default())
        .await;
    assert!(matches!(deleted, Ok(())), "{deleted:?}");
    let _ = elsewhere;

    // Inside the owner's organization, an account it shared the block with to view may not take
    // its lease, nor change it.
    let mut viewer = harness.member("viewer@example.com").await;
    let viewer_account = viewer.id();
    viewer.personal().await;
    let link = owner.link().await;
    let accepted = viewer.accept(link, &[]).await;
    assert!(matches!(accepted, Ok(())), "{accepted:?}");
    let granted = owner.grant(block, viewer_account, Access::View).await;
    assert!(matches!(granted, Ok(())), "{granted:?}");
    viewer.join_session(block).await;
    let claimed = viewer.claim(block).await;
    assert!(
        refused_as(&claimed, ErrorCode::PermissionDenied),
        "{claimed:?}"
    );
    let stolen = viewer
        .call(|peer| {
            peer.write::<()>(be_block_protocol::Op::HoldObjects {
                block,
                objects: vec![unheld.hash()],
                hold: Hold::Lasting,
            })
        })
        .await;
    assert!(
        refused_as(&stolen, ErrorCode::PermissionDenied),
        "{stolen:?}"
    );

    // The owner was relayed nothing of any of it, and its block is as it was.
    owner.round_trip().await;
    let heard: Vec<&Notice> = owner
        .notifications
        .iter()
        .filter(|notice| matches!(notice, Notice::Relayed { .. }))
        .collect();
    assert!(heard.is_empty(), "the owner heard the attacker: {heard:?}");
    let after = owner.read_block(block).await;
    assert_eq!(
        (after.head, after.parent, after.metadata),
        (before.head, before.parent, before.metadata)
    );
    let state = owner.joined_state(block).await;
    assert_eq!(state.holder(), session.holder(), "the lease changed hands");
    assert!(
        !state.has(impostor),
        "the attacker is in the owner's session"
    );

    harness.stop().await;
}
