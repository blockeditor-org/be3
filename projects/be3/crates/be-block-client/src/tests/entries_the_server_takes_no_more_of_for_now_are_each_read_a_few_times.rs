use super::*;

/// The server takes only so many entries a minute, so those past them wait through a drain.
#[tokio::test]
async fn entries_the_server_takes_no_more_of_for_now_are_each_read_a_few_times() {
    const ENTRIES: u64 = be_server::log::MAX_ENTRIES_PER_MINUTE as u64 + 100;
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let chat = workspace(&owner, "Chat").await;
    let token = owner.token();
    owner.detach();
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
    assert!(
        owner.pending().operations >= 100,
        "the server took them all"
    );
    assert!(
        read <= 5 * ENTRIES,
        "sending {ENTRIES} entries read {read} waiting operations"
    );
    harness.stop().await;
}
