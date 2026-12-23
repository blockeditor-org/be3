use super::*;

/// An entry and an edit made offline are sealed under a key Dave holds, who loses access before
/// this device is back; and then the server fails to read the log that says so. Neither is sent
/// until it can, and then under a key he never gets.
#[tokio::test]
async fn what_waits_under_a_key_no_log_can_be_read_to_judge_is_not_sent() {
    let harness = Harness::start().await;
    let revoked = revoked(&harness).await;
    let dave = harness.member(&revoked.admin, "dave@example.com").await;
    revoked
        .admin
        .grant(revoked.team, dave.account(), Access::View)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let online = harness.device(&revoked.carol, &refs, &store).await;
    assert_eq!(text(&online, revoked.note).await, "before");
    let shared = online.sealing_key(revoked.note).await.unwrap();
    drop(online);
    dave.refresh_keys(None).await.unwrap();
    assert!(dave.keys().has(shared));
    let offline = harness.offline(&revoked.carol, &refs, &store);
    offline
        .append(
            revoked.note,
            "test.app",
            b"offline",
            be_block_content::Along::default(),
        )
        .await
        .unwrap();
    offline
        .save(revoked.note, &TextBlock::of("offline"), revoked.head)
        .await
        .unwrap();
    drop(offline);
    revoked
        .admin
        .grant(revoked.team, dave.account(), Access::None)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();

    // Not the log's last entry, which the server reads as a device connects.
    revoked
        .admin
        .grant(revoked.team, revoked.bob.account(), Access::View)
        .await
        .unwrap();
    let database = harness.database();
    database
        .execute_batch(&format!(
            "CREATE TEMP TABLE revocation AS SELECT * FROM access_log WHERE block_id = '{}'
             ORDER BY position DESC LIMIT 1 OFFSET 1;
             UPDATE access_log SET entry = x'' FROM revocation
             WHERE access_log.block_id = revocation.block_id
             AND access_log.position = revocation.position",
            revoked.team
        ))
        .unwrap();
    let back = harness.device(&revoked.carol, &refs, &store).await;
    let drained = back.drain(|_| false).await;
    assert_eq!(
        back.pending().operations,
        2,
        "something was sent: {drained:?}"
    );

    database
        .execute_batch(
            "UPDATE access_log SET entry = revocation.entry FROM revocation
             WHERE access_log.block_id = revocation.block_id
             AND access_log.position = revocation.position",
        )
        .unwrap();
    let drained = back.drain(|_| false).await;
    assert_eq!(back.pending().operations, 0, "{drained:?}");
    assert_eq!(text(&revoked.admin, revoked.note).await, "offline");
    let page = revoked.admin.read_log(revoked.note, 0, 10).await.unwrap();
    assert_eq!(page.entries.len(), 1);
    let written =
        be_block_store::sealed_key(page.entries[0].entry.payload.as_ref().unwrap()).unwrap();
    assert_ne!(written, shared);
    dave.refresh_keys(None).await.unwrap();
    assert!(!dave.keys().has(written));

    harness.stop().await;
}
