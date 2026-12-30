use super::*;

/// The logs of a contact's note and of one made in it since with its own members hide from a viewer
/// whom they lowered, so once their device restarts it holds the keys for presence alone. It still
/// checks both logs: raised to Edit it writes in both, and it may leave.
#[tokio::test]
async fn a_viewer_through_a_contact_edits_and_leaves_after_a_restart() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let maker = harness.member(&owner, "maker@example.com").await;
    let viewer = harness.member(&owner, "viewer@example.com").await;
    let gone = harness.member(&owner, "gone@example.com").await;
    befriend(&maker, &viewer).await;
    befriend(&maker, &gone).await;
    let note = maker.create::<TextContent>(BlockParent::Root).await;
    let note = note.unwrap();
    let share = async |block, peer: &Peer<MemoryStore>| {
        let identity = maker.verified_identity(peer.account()).unwrap();
        let shared = maker.share(block, peer.account(), Access::View, &identity);
        shared.await.unwrap();
    };
    share(note, &viewer).await;
    let hiding = async |block| {
        share(block, &gone).await;
        let removed = maker.grant(block, gone.account(), Access::None).await;
        removed.unwrap();
        let saved = maker.save(block, &TextBlock::of("before"), None).await;
        saved.unwrap().published().expect("it is saved");
    };
    hiding(note).await;

    let (refs, store) = (refs::RefsDb::memory(), MemoryStore::new());
    let before = harness.device(&viewer, &refs, &store).await;
    assert_eq!(text(&before, note).await, "before");
    before.checked_access(note).await.unwrap();
    before.write_waiting().unwrap();
    drop(before);
    let inner = maker.create::<TextContent>(BlockParent::Block(note)).await;
    let inner = inner.unwrap();
    hiding(inner).await;

    let restarted = harness.device(&viewer, &refs, &store).await;
    for block in [note, inner] {
        assert_eq!(text(&restarted, block).await, "before");
        let key = restarted.keys().scope_key(block).expect("it holds the key");
        assert!(restarted.keys().relays(key), "for presence alone");
        restarted.checked_access(block).await.unwrap();
    }

    let checked = be_block_keys::signatures_verified();
    let both = Some(vec![note, inner]);
    restarted.refresh_keys(both).await.unwrap();
    let checked = be_block_keys::signatures_verified() - checked;
    assert_eq!(checked, 0, "a log that settles nothing is not read again");

    let raised = maker.grant(note, viewer.account(), Access::Edit).await;
    raised.unwrap();
    for block in [note, inner] {
        let head = restarted.summary(block).await.unwrap().head;
        let saved = restarted.save(block, &TextBlock::of("theirs"), head).await;
        saved.unwrap().published().expect("it is saved");
        assert_eq!(text(&maker, block).await, "theirs");
    }
    restarted.leave(note).await.unwrap();

    harness.stop().await;
}
