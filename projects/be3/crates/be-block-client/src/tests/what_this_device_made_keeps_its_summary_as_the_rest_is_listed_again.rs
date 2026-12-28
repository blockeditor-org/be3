use super::*;

/// A damaged row of what the server listed has all of it listed again, short of the summaries of the
/// blocks with something of this device's: a refused entry, an edit no commit holds, a commit that
/// waits. A summary of the server's that does not read itself closes its block only where the server
/// may no longer say it, as for the block with the refused entry.
#[tokio::test]
async fn what_this_device_made_keeps_its_summary_as_the_rest_is_listed_again() {
    let harness = Harness::start().await;
    let revoked = revoked(&harness).await;
    let (admin, carol) = (&revoked.admin, &revoked.carol);
    let parent = BlockParent::Block(revoked.team);
    let edited = admin.create::<TextContent>(parent).await.unwrap();
    let waiting = admin.create::<TextContent>(parent).await.unwrap();
    let other = admin.create::<TextContent>(parent).await.unwrap();
    for block in [edited, waiting] {
        admin
            .grant(block, carol.account(), Access::Edit)
            .await
            .unwrap();
    }
    admin.tend().await.unwrap();
    let file = RefsFile::new();
    let store = MemoryStore::new();
    {
        let online = harness.device(carol, &file.open(), &store).await;
        for block in [revoked.note, edited, waiting, other] {
            online.open::<TextContent>(block).await.unwrap();
        }
        online.write_waiting().unwrap();
    }
    {
        let offline = harness.offline(carol, &file.open(), &store);
        let kept = offline
            .append(
                revoked.note,
                "test.app",
                b"written away",
                be_block_content::Along::default(),
            )
            .await
            .unwrap();
        assert!(matches!(kept, Appended::Kept { .. }), "{kept:?}");
        offline.write_waiting().unwrap();
    }
    admin
        .grant(revoked.team, carol.account(), Access::View)
        .await
        .unwrap();
    admin.tend().await.unwrap();
    {
        let back = harness.device(carol, &file.open(), &store).await;
        back.drain(|_| false).await.unwrap();
        assert_eq!(back.refused_entries(revoked.note).len(), 1);
        back.write_waiting().unwrap();
    }
    {
        let offline = harness.offline(carol, &file.open(), &store);
        offline
            .keep_open_edits(
                edited,
                crate::OpenEdits::default(),
                vec![(
                    1,
                    crate::KeptEdit::Frame {
                        editor: 1,
                        bytes: b"an edit".to_vec(),
                    },
                )],
                Vec::new(),
                true,
                Vec::new(),
            )
            .await
            .unwrap();
        let head = offline.newest_head(waiting).await.unwrap();
        (offline.save(waiting, &TextBlock::of("away"), head).await).unwrap();
        assert_eq!(offline.pending().operations, 1);
        offline.write_waiting().unwrap();
    }

    let damage = |block: Uuid| {
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET value = X'ff' WHERE kind = ?1 AND key = ?2",
                rusqlite::params![
                    refs::Table::Summary.code(),
                    be_wasm_schema::encode(&block).unwrap()
                ],
            )
            .unwrap();
        assert_eq!(damaged, 1);
    };
    damage(other);
    let healed = harness.offline(carol, &file.open(), &store);
    for block in [revoked.note, edited, waiting] {
        assert!(
            healed.kept_summary(block).is_some(),
            "{block} keeps its own"
        );
    }
    for block in [other, revoked.team] {
        assert!(
            healed.kept_summary(block).is_none(),
            "{block} is listed again"
        );
    }
    let unsent = healed.unsent();
    assert_eq!(unsent.len(), 1);
    assert!(
        unsent[0].access.is_some_and(Access::can_view),
        "it is no block out of reach"
    );
    let unsealed = healed.unsealed_here();
    assert!(unsealed.iter().any(|summary| summary.id == edited));
    healed.write_waiting().unwrap();
    drop(healed);

    damage(waiting);
    let healed = harness.offline(carol, &file.open(), &store);
    assert_eq!(healed.pending().operations, 1, "it still waits");
    drop(healed);

    // A summary whose key does not read may be of any block: it stops the organization while the
    // refused entry's has none.
    let key = |block: Uuid| be_wasm_schema::encode(&block).unwrap();
    let rename = |from: &[u8], to: &[u8]| {
        let renamed = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET key = ?3 WHERE kind = ?1 AND key = ?2",
                rusqlite::params![refs::Table::Summary.code(), from, to],
            )
            .unwrap();
        assert_eq!(renamed, 1);
    };
    rename(&key(edited), &key(edited)[..3]);
    let healed = harness.offline(carol, &file.open(), &store);
    assert!(healed.kept_summary(edited).is_none());
    assert!(healed.unsent()[0].access.is_some_and(Access::can_view));
    healed.write_waiting().unwrap();
    drop(healed);

    rename(&key(revoked.note), &key(revoked.note)[..3]);
    let config = harness.config(carol, &file.open());
    let error = Peer::cached(config, carol.account(), store.clone())
        .err()
        .expect("it does not open");
    assert!(error.misread().is_some(), "{error}");
    rename(&key(revoked.note)[..3], &key(revoked.note));
    damage(revoked.note);
    let healed = harness.offline(carol, &file.open(), &store);
    assert_eq!(healed.unread(revoked.note), Some(Misread::Damaged));
    assert_eq!(healed.unread(waiting), None);
    harness.stop().await;
}
