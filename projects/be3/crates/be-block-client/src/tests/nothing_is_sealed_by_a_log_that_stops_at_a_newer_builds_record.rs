use super::*;

/// A newer build revokes Bob with a kind of record this one does not know, on a connection where
/// this device had read the log: an edit made here is kept and not sent under the key Bob holds,
/// nor is a key made by a log whose newest entry is not known. Once the record reads, as after an
/// update, the edit goes out under a key Bob never gets.
#[tokio::test]
async fn nothing_is_sealed_by_a_log_that_stops_at_a_newer_builds_record() {
    let harness = Harness::start().await;
    let ada = harness.owner("ada@example.com").await;
    let bob = harness.member(&ada, "bob@example.com").await;
    let team = workspace(&ada, "Team").await;
    let note = ada
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let chat = ada
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    ada.grant(team, bob.account(), Access::View).await.unwrap();
    ada.tend().await.unwrap();
    let relay = harness.relay();
    let older = harness.second(&ada).await;
    reconnect_through(&relay, &older, &ada).await;
    let before = older
        .save(note, &TextBlock::of("before"), None)
        .await
        .unwrap()
        .published();
    assert_eq!(text(&bob, note).await, "before");

    let mut revocation = ada
        .access_log(team)
        .await
        .unwrap()
        .pop()
        .unwrap()
        .record
        .clone();
    let Record::Grant(grant) = &mut revocation else {
        panic!("the last record is Bob's grant");
    };
    grant.level = Level::None;
    relay.serve_as_newer(Some(&revocation));
    ada.grant(team, bob.account(), Access::None).await.unwrap();
    let newer = |error: &ClientError| matches!(error, ClientError::Newer(log) if *log == team);
    assert!(newer(&older.checked_access(team).await.unwrap_err()));

    let epochs_before = epochs(&older, team);
    let kept = older.save(note, &TextBlock::of("after"), before).await;
    assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
    // In `chat` it is all there is to send, so it alone says why it waits.
    for block in [note, chat] {
        let said = older
            .append(
                block,
                "test.app",
                b"said",
                be_block_content::Along::default(),
            )
            .await;
        assert!(matches!(said, Ok(Appended::Kept { .. })), "{said:?}");
    }
    for _ in 0..=crate::peer::WITHHELD_DRAINS {
        let drained = older.drain(|_| false).await.unwrap();
        for waits in [note, chat] {
            assert!(
                drained.iter().any(|outcome| matches!(
                    outcome,
                    Drained::Failed { block, why }
                        if *block == waits && matches!(**why, ClientError::Newer(of) if of == team)
                )),
                "{drained:?}"
            );
        }
    }
    assert!(older.unsent().is_empty(), "the edit was set aside");
    assert!(newer(&older.sealing_key(note).await.unwrap_err()));
    assert!(newer(&older.rotate(team).await.unwrap_err()));
    assert!(newer(
        &older
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap_err()
    ));
    assert_eq!(epochs(&older, team), epochs_before);
    let served = harness.second(&ada).await;
    assert_eq!(text(&served, note).await, "before");
    for block in [note, chat] {
        assert!(ada.read_log(block, 0, 10).await.unwrap().entries.is_empty());
    }

    relay.serve_as_newer(None);
    older.drain(|_| false).await.unwrap();
    assert_eq!(older.pending().operations, 0);
    assert_eq!(text(&served, note).await, "after");
    for block in [note, chat] {
        let said = ada.read_log(block, 0, 10).await.unwrap();
        assert_eq!(said.entries[0].bytes(), Some(&b"said"[..]));
    }
    let written = older.keys().keys_of(note, KeyKind::Data).last().unwrap().id;
    bob.refresh_keys(None).await.unwrap();
    assert!(!bob.keys().has(written));

    harness.stop().await;
}
