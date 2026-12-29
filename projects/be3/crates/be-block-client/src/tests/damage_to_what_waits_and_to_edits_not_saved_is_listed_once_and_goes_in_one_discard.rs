use be_block_content::Misread;
use be_type_text::TextBlock;

use super::*;

/// A block with a damaged change that waits and damaged edits no commit holds yet does not open,
/// and is listed once: one discard lets go of both, with the change set aside before, and the block
/// is as the server has it, on this device's next start too.
#[tokio::test]
async fn damage_to_what_waits_and_to_edits_not_saved_is_listed_once_and_goes_in_one_discard() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let note = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let team = workspace(&laptop, "Team").await;
        let note = note_offline(&laptop, "before", team).await;
        laptop.drain(|_| false).await.unwrap();
        note
    };
    {
        let offline = harness.offline(&owner, &file.open(), &store);
        for said in ["set aside", "away"] {
            let on = offline.local_head(note);
            (offline.save(note, &TextBlock::of(said), on).await).unwrap();
            if said == "set aside" {
                let quota = crate::Aside::Refused(ErrorCode::OverQuota);
                offline.move_to_unsent(note, Some(quota)).unwrap();
            }
        }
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
    file.damage_waiting(note, 0);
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
        let listed: Vec<_> = (laptop.unsent().into_iter())
            .map(|unsent| (unsent.block, unsent.refused))
            .collect();
        assert_eq!(listed, [(note, Some(crate::Unsendable::Damaged))]);

        assert_eq!(laptop.discard_unsent(note).unwrap(), [note]);
        laptop.may_edit_again(note).unwrap();
        laptop.write_waiting().unwrap();
    }
    let laptop = harness.device(&owner, &file.open(), &store).await;
    assert_eq!(laptop.unread(note), None);
    assert!(laptop.unsent().is_empty());
    assert_eq!(laptop.pending().operations, 0);
    assert_eq!(text(&laptop, note).await, "before");
    let on = laptop.local_head(note);
    (laptop.save(note, &TextBlock::of("after"), on).await).unwrap();
    laptop.drain(|_| false).await.unwrap();
    assert_eq!(text(&owner, note).await, "after");
    harness.stop().await;
}
