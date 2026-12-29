use be_block_content::Misread;
use be_type_text::TextBlock;

use super::*;

/// A block with a damaged change that waits and damaged edits no commit holds yet does not open,
/// and is listed once: one discard lets go of both, or of neither where the device can't write that.
/// What waited before the damage is still sent, and so is what was said in its log since; and what was
/// set aside before is listed for what it is, on this device's next start too.
#[tokio::test]
async fn damage_to_what_waits_and_to_edits_not_saved_is_listed_once_and_goes_in_one_discard() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let quota = crate::Aside::Refused(ErrorCode::OverQuota);
    let note = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        let note = note_offline(&laptop, "before", team).await;
        laptop.drain(|_| false).await.unwrap();
        note
    };
    {
        let offline = harness.offline(&owner, &file.open(), &store);
        for said in ["set aside", "kept", "away"] {
            let on = offline.local_head(note);
            (offline.save(note, &TextBlock::of(said), on).await).unwrap();
            if said == "set aside" {
                offline.move_to_unsent(note, Some(quota)).unwrap();
            }
        }
        let along = be_block_content::Along::default();
        (offline.append(note, "test.app", b"said", along).await).unwrap();
        let edit = crate::KeptEdit::Frame {
            editor: 1,
            bytes: b"an edit".to_vec(),
        };
        let edits = vec![(1, edit)];
        let kept = crate::OpenEdits::default();
        (offline.keep_open_edits(note, kept, edits, Vec::new(), true, Vec::new()))
            .await
            .unwrap();
        offline.write_waiting().unwrap();
    }
    let listed = |peer: &Peer<MemoryStore>| -> Vec<_> {
        let unsent = peer.unsent().into_iter();
        unsent
            .map(|unsent| (unsent.block, unsent.refused))
            .collect()
    };
    file.damage_waiting(note, 1);
    let damaged = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "UPDATE refs SET value = X'' WHERE kind = ?1 AND instr(key, ?2) > 0",
            rusqlite::params![refs::Table::OpenEdit.code(), note.as_bytes()],
        )
        .unwrap();
    assert_eq!(damaged, 1);

    {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        assert_eq!(laptop.unread(note), Some(Misread::Damaged));
        assert_eq!(listed(&laptop), [(note, Some(crate::Unsendable::Damaged))]);

        let database = rusqlite::Connection::open(&file.0).unwrap();
        let full = "CREATE TRIGGER full BEFORE DELETE ON refs
                    BEGIN SELECT RAISE(ABORT, 'the disk is full'); END";
        database.execute_batch(full).unwrap();
        let damaged = Some(crate::Unsendable::Damaged);
        assert!(laptop.discard_unsent(note, damaged).is_err());
        assert!(!laptop.discarded(note), "what is typed now is kept");
        assert_eq!(listed(&laptop), [(note, damaged)]);
        database.execute_batch("DROP TRIGGER full").unwrap();
        drop(database);

        let gone = laptop.discard_unsent(note, damaged).unwrap();
        assert_eq!(gone, [(note, false)]);
        laptop.replica_gone(note);
        laptop.write_waiting().unwrap();
    }
    let laptop = harness.device(&owner, &file.open(), &store).await;
    assert_eq!(laptop.unread(note), None);
    let set_aside = crate::Unsendable::SetAside(quota);
    assert_eq!(listed(&laptop), [(note, Some(set_aside))]);
    assert_eq!(laptop.pending().operations, 2);
    assert_eq!(text(&laptop, note).await, "kept");
    assert_eq!(discard_listed(&laptop, note), [note]);
    assert!(laptop.unsent().is_empty());
    laptop.drain(|_| false).await.unwrap();
    assert_eq!(text(&owner, note).await, "kept");
    let on = laptop.local_head(note);
    let saved = laptop.save(note, &TextBlock::of("after"), on).await;
    assert!(matches!(saved, Ok(Saved::Published(_))), "{saved:?}");
    assert_eq!(text(&owner, note).await, "after");
    harness.stop().await;
}
