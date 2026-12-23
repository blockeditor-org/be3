use super::*;

/// An entry the server refuses because its own store failed is no fault of the entry: it is
/// answered as kept, waits in the outbox, and is sent once the store works again.
#[tokio::test]
async fn an_entry_the_server_could_not_store_waits_and_is_sent_once() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let note = note(&owner).await;
    let database = harness.database();
    database
        .execute_batch("ALTER TABLE block_logs RENAME TO away")
        .unwrap();
    let appended = owner
        .append(
            note,
            "test.app",
            b"said",
            be_block_content::Along::default(),
        )
        .await
        .unwrap();
    assert!(matches!(appended, Appended::Kept { .. }), "{appended:?}");
    assert!(owner.refused_entries(note).is_empty());
    assert_eq!(owner.pending().operations, 1);

    database
        .execute_batch("ALTER TABLE away RENAME TO block_logs")
        .unwrap();
    owner.drain(|_| false).await.unwrap();
    assert_eq!(owner.pending().operations, 0);
    let page = owner.read_log(note, 0, 10).await.unwrap();
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].bytes(), Some(&b"said"[..]));

    harness.stop().await;
}
