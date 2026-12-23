use super::*;

/// A host counts what waits and names the first of it at every step while it is sent.
#[tokio::test]
async fn telling_what_waits_reads_no_more_of_it_however_much_waits() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    owner.detach();
    for entry in 0..50 {
        let along = be_block_content::Along::default();
        let said = format!("entry {entry}");
        owner
            .append(chat, "test.app", said.as_bytes(), along)
            .await
            .unwrap();
    }

    let before = owner.outbox_visited();
    assert_eq!(owner.pending().operations, 50);
    assert_eq!(owner.outbox_front(2), [("append", chat); 2]);
    assert_eq!(owner.outbox_visited() - before, 2);
    harness.stop().await;
}
