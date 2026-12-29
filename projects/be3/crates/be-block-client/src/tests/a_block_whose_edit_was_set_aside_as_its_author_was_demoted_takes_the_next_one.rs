use super::*;

async fn grant_carol(revoked: &Revoked, access: Access) {
    revoked
        .admin
        .grant(revoked.team, revoked.carol.account(), access)
        .await
        .unwrap();
    revoked.admin.tend().await.unwrap();
}

/// An edit sealed under a key outdated since, set aside as its author is demoted by the time it is
/// sent, holds back nothing made of its block on the server's head
/// once its author may write again: the block takes the next edit, under a new epoch of the
/// team Bob never gets. The one set aside stays so until it is discarded, and the head uploads
/// as before.
#[tokio::test]
async fn a_block_whose_edit_was_set_aside_as_its_author_was_demoted_takes_the_next_one() {
    let harness = Harness::start().await;
    let revoked = revoked(&harness).await;
    let made_up = plant(&harness, &revoked, None);
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let online = harness.device(&revoked.carol, &refs, &store).await;
    assert_eq!(text(&online, revoked.note).await, "before");
    drop(online);
    let offline = harness.offline(&revoked.carol, &refs, &store);
    let saved = offline
        .save(revoked.note, &TextBlock::of("offline"), revoked.head)
        .await;
    assert!(matches!(saved, Ok(Saved::Kept(_))), "{saved:?}");
    drop(offline);
    grant_carol(&revoked, Access::View).await;
    let back = harness.device(&revoked.carol, &refs, &store).await;
    back.drain(|_| false).await.unwrap();
    assert!(back.is_unsent(revoked.note));
    grant_carol(&revoked, Access::Edit).await;

    // Made while it waits, on what the server has: it is sent, under a key Bob lacks.
    let since = back
        .save(revoked.note, &TextBlock::of("while it waits"), revoked.head)
        .await;
    let Ok(Saved::Published(since)) = since else {
        panic!("{since:?}");
    };
    assert_eq!(text(&revoked.admin, revoked.note).await, "while it waits");
    assert_ne!(back.sealing_key(revoked.note).await.unwrap(), made_up);
    assert!(back.is_unsent(revoked.note));

    assert_eq!(discard_listed(&back, revoked.note), [revoked.note]);
    let head = back.summary(revoked.note).await.unwrap().head;
    assert_eq!(head, Some(since));
    back.hold(
        revoked.note,
        &[head.unwrap().hash()],
        be_block_protocol::Hold::Lasting,
    )
    .await
    .unwrap();
    // As a replica opening does: what is made next is kept once a join says that Carol may edit.
    back.join_session(revoked.note, BUILD).await.unwrap();
    let next = back
        .save(revoked.note, &TextBlock::of("next"), head)
        .await
        .unwrap();
    assert!(matches!(next, Saved::Published(_)), "{next:?}");
    assert_eq!(text(&revoked.admin, revoked.note).await, "next");
    let written = back.sealing_key(revoked.note).await.unwrap();
    assert_ne!(written, made_up);
    revoked.bob.refresh_keys(None).await.unwrap();
    assert!(!revoked.bob.keys().has(written));

    harness.stop().await;
}
