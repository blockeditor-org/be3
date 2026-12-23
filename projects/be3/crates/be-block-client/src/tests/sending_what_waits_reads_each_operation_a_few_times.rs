use super::*;

/// A device sends many edits of a block it made offline, and many entries of its log: the drain
/// reads each waiting operation a few times, however many of the block wait behind it.
#[tokio::test]
async fn sending_what_waits_reads_each_operation_a_few_times() {
    const EDITS: u64 = 40;
    const ENTRIES: u64 = 200;
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let note = owner
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let mut head = owner
        .save(note, &TextBlock::of("online"), None)
        .await
        .unwrap()
        .published();
    let chat = workspace(&owner, "Chat").await;
    let token = owner.token();
    owner.detach();
    for edit in 0..EDITS {
        let saved = owner
            .save(note, &TextBlock::of(&format!("edit {edit}")), head)
            .await
            .unwrap();
        let Saved::Kept(kept) = saved else {
            panic!("an edit made offline is kept: {saved:?}");
        };
        head = Some(kept);
    }
    for entry in 0..ENTRIES {
        let along = be_block_content::Along::default();
        let said = format!("entry {entry}");
        owner
            .append(chat, "test.app", said.as_bytes(), along)
            .await
            .unwrap();
    }

    harness.reconnect(&owner, token).await;
    let before = owner.outbox_visited();
    owner.drain(|_| false).await.unwrap();
    let read = owner.outbox_visited() - before;
    assert_eq!(owner.pending().operations, 0);
    assert!(
        read <= 5 * (EDITS + ENTRIES),
        "sending {EDITS} edits and {ENTRIES} entries read {read} waiting operations"
    );
    let another = harness.second(&owner).await;
    assert_eq!(text(&another, note).await, format!("edit {}", EDITS - 1));
    assert_eq!(
        another.read_log(chat, 0, 1).await.unwrap().head.size,
        ENTRIES
    );
    harness.stop().await;
}
