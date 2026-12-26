use be_block_store::ObjectStore;
use be_type_text::TextContent;

use crate::{KeptEdit, OpenEdits, refs};

use super::*;

/// A row on the disk may still name an object that only a row yet to be written no longer does: a
/// crash after the object went would leave it naming nothing. So a collection writes first, and
/// removes nothing where the disk takes no more.
#[tokio::test]
async fn a_collection_writes_what_waits_before_it_removes_anything() {
    let harness = Harness::start().await;
    let owner = harness.owner("writer@example.com").await;
    let database = RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &database, &store).await;
    let folder = workspace(&laptop, "Parts").await;
    let make = || laptop.create::<TextContent>(BlockParent::Block(folder));
    let (block, edited) = (make().await.unwrap(), make().await.unwrap());
    let mut writer = laptop.part_writer(block).await.unwrap();
    writer.write(&pseudorandom(16 * 1024, 5)).unwrap();
    let written = writer.finish().unwrap();
    let part = written.part().expect("bytes were written");
    let objects = laptop.part_objects(&[part]).unwrap();
    drop(written);
    laptop
        .keep_open_edits(
            edited,
            OpenEdits::default(),
            vec![(
                1,
                KeptEdit::Frame {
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
    assert!(laptop.any_waits());

    database.refuse(refs::Table::OpenEdit, true);
    assert!(laptop.collect_unnamed(&Default::default()).is_err());
    for object in &objects {
        assert!(store.has(*object).unwrap(), "{object} stays");
    }

    database.refuse(refs::Table::OpenEdit, false);
    let removed = laptop.collect_unnamed(&Default::default()).unwrap();
    assert_eq!(removed, objects.len());
    assert!(!laptop.any_waits());

    harness.stop().await;
}
