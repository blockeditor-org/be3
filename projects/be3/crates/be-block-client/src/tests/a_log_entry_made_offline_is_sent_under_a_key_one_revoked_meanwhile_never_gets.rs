use super::*;

/// An entry and its announcement made offline are sealed under a key Dave holds, who loses access
/// before this device is back. Both are sealed again under a key he never gets before the entry
/// is sent, and its author's signature still holds.
#[tokio::test]
async fn a_log_entry_made_offline_is_sent_under_a_key_one_revoked_meanwhile_never_gets() {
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
    let along = be_block_content::Along {
        announcement: Some(be_block_content::Announcement {
            key: "said".to_owned(),
            text: "Carol said something".to_owned(),
            several: "Carol said several things".to_owned(),
            mentions: Vec::new(),
        }),
        redacts: None,
    };
    let kept = offline
        .append(revoked.note, "test.app", b"offline", along)
        .await
        .unwrap();
    assert!(matches!(kept, Appended::Kept { .. }), "{kept:?}");
    assert_eq!(
        waiting_keys(&offline, revoked.note),
        [shared, shared],
        "the entry was not sealed under the key Dave holds, so the test shows nothing"
    );
    drop(offline);
    revoked
        .admin
        .grant(revoked.team, dave.account(), Access::None)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();

    let back = harness.device(&revoked.carol, &refs, &store).await;
    let drained = back.drain(|_| false).await.unwrap();
    assert!(
        drained
            .iter()
            .any(|outcome| matches!(outcome, Drained::Appended { .. })),
        "the entry was not sent: {drained:?}"
    );
    assert_eq!(back.pending().operations, 0);
    let page = revoked.admin.read_log(revoked.note, 0, 10).await.unwrap();
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].bytes(), Some(&b"offline"[..]));
    let written =
        be_block_store::sealed_key(page.entries[0].entry.payload.as_ref().unwrap()).unwrap();
    assert_ne!(written, shared);
    dave.refresh_keys(None).await.unwrap();
    assert!(!dave.keys().has(written));
    let logged = &page.entries[0];
    assert_eq!(
        revoked
            .admin
            .verify_entry(
                revoked.note,
                "test.app",
                logged.entry.author,
                logged.entry.id,
                logged.entry.arrival,
                logged.opened.as_ref().unwrap(),
                &logged.entry.signature,
            )
            .await
            .unwrap(),
        Signer::Verified
    );

    harness.stop().await;
}

/// The keys the entry waiting in `block`'s outbox and its announcement are sealed under.
fn waiting_keys(peer: &Peer<MemoryStore>, block: Uuid) -> Vec<Uuid> {
    peer.waiting_entries(block)
        .iter()
        .map(|sealed| be_block_store::sealed_key(sealed).unwrap())
        .collect()
}
