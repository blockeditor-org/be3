use super::*;

use be_type_text::{TextBlock, TextContent};

/// A block with a refused edit and damaged ones no commit holds is listed for the damage, and
/// discarding it lets go of that alone: the refused edit is then listed for what it is. One whose
/// server's head is damaged besides is neither restored nor discarded, however often it is asked for.
#[tokio::test]
async fn damaged_edits_are_let_go_of_apart_from_what_was_set_aside() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let (edited, headless) = {
        let laptop = harness.device(&owner, &file.open(), &store).await;
        let folder = BlockParent::Block(workspace(&laptop, "Team").await);
        let edited = laptop.create::<TextContent>(folder).await.unwrap();
        let headless = laptop.create::<TextContent>(folder).await.unwrap();
        for block in [edited, headless] {
            (laptop.save(block, &TextBlock::of("here"), None).await).unwrap();
        }
        laptop.write_waiting().unwrap();
        (edited, headless)
    };
    let quota = crate::Aside::Refused(ErrorCode::OverQuota);
    {
        let offline = harness.offline(&owner, &file.open(), &store);
        for block in [edited, headless] {
            let head = offline.newest_head(block).await.unwrap();
            (offline.save(block, &TextBlock::of("away"), head).await).unwrap();
            offline.move_to_unsent(block, Some(quota)).unwrap();
        }
        let edit = crate::KeptEdit::Frame {
            editor: 1,
            bytes: b"an edit".to_vec(),
        };
        let edits = vec![(1, edit)];
        let kept = crate::OpenEdits::default();
        (offline.keep_open_edits(edited, kept, edits, Vec::new(), true, Vec::new()))
            .await
            .unwrap();
        offline.write_waiting().unwrap();
    }
    for (block, table) in [
        (edited, refs::Table::OpenEdit),
        (headless, refs::Table::Remote),
    ] {
        let damaged = rusqlite::Connection::open(&file.0)
            .unwrap()
            .execute(
                "UPDATE refs SET value = X'' WHERE kind = ?1 AND instr(key, ?2) > 0",
                rusqlite::params![table.code(), block.as_bytes()],
            )
            .unwrap();
        assert_eq!(damaged, 1, "{table:?}");
    }
    let refused = |peer: &Peer<MemoryStore>, block: Uuid| {
        let unsent = peer.unsent();
        let unsent = unsent.iter().find(|unsent| unsent.block == block);
        unsent.map(|unsent| (unsent.refused, unsent.commits.len()))
    };
    let set_aside = Some((Some(crate::Unsendable::SetAside(quota)), 1));

    {
        let offline = harness.offline(&owner, &file.open(), &store);
        assert_eq!(
            refused(&offline, edited),
            Some((Some(crate::Unsendable::Damaged), 1))
        );
        assert_eq!(offline.discard_unsent(edited).unwrap(), [edited]);
        assert_eq!(offline.unread(edited), None);
        assert_eq!(refused(&offline, edited), set_aside);
        offline.write_waiting().unwrap();
    }
    for _ in 0..2 {
        let offline = harness.offline(&owner, &file.open(), &store);
        assert_eq!(refused(&offline, edited), set_aside);
        assert_eq!(offline.unread(headless), Some(Misread::Damaged));
        assert!(offline.restore_unsent(headless).unwrap().is_empty());
        assert!(offline.discard_unsent(headless).unwrap().is_empty());
        assert_eq!(refused(&offline, headless), set_aside);
        assert_eq!(offline.pending().operations, 0);
        offline.write_waiting().unwrap();
    }
    let offline = harness.offline(&owner, &file.open(), &store);
    assert_eq!(offline.restore_unsent(edited).unwrap(), [edited]);
    harness.stop().await;
}
