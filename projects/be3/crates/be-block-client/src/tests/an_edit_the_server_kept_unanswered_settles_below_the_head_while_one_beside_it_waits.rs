use super::*;

/// The server took the first of two edits and its answer was lost, then another device published
/// on it: the first is below the server's head and settles, while the second, built on it too
/// but not in the head, waits to be merged.
#[tokio::test]
async fn an_edit_the_server_kept_unanswered_settles_below_the_head_while_one_beside_it_waits() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let team = workspace(&laptop, "Team").await;
    let note = laptop
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let base = laptop
        .save(note, &TextBlock::of("one"), None)
        .await
        .unwrap()
        .published();
    drop(laptop);

    let offline = harness.offline(&owner, &refs, &store);
    offline
        .save(note, &TextBlock::of("two"), base)
        .await
        .unwrap();
    let two = offline.local_head(note).unwrap();
    // Sends the edit from what the device had kept by then, so `offline` hears no answer.
    let answered = harness.offline(&owner, &refs, &store);
    harness.reconnect(&answered, owner.token()).await;
    answered.drain(|_| false).await.unwrap();
    offline
        .save(note, &TextBlock::of("two and a half"), Some(two))
        .await
        .unwrap();
    let ours = offline.local_head(note).unwrap();
    let phone = harness.second(&owner).await;
    let theirs = phone
        .save(note, &TextBlock::of("three"), Some(two))
        .await
        .unwrap()
        .published()
        .unwrap();

    harness.reconnect(&offline, owner.token()).await;
    let reconciled = offline.reconcile(note, Some(theirs)).await.unwrap();
    assert!(
        matches!(
            reconciled,
            Reconciled::Merge { base: Some(from), shared: None, ours: mine, theirs: head }
                if (from, mine, head) == (two, ours, theirs)
        ),
        "{reconciled:?}"
    );
    assert_eq!(
        offline.pending_commits(note),
        [ours],
        "only the edit the server lacks waits"
    );
    assert_eq!(offline.local_head(note), Some(ours));
    harness.stop().await;
}
