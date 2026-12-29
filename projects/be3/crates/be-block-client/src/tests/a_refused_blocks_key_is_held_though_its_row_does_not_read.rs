use be_type_text::{TextBlock, TextContent};

use super::*;

/// The server never had the keys of a block it refused to make, so a damaged row of one is made
/// good from the block's making, which is set aside with them.
#[tokio::test]
async fn a_refused_blocks_key_is_held_though_its_row_does_not_read() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let (file, store) = (RefsFile::new(), MemoryStore::new());
    let device = harness.device(&owner, &file.open(), &store).await;
    let block = Uuid::now_v7();
    // A name too large for the server.
    let named = be_block_content::BlockMetadata::named("n".repeat(70 * 1024));
    device
        .keep_creation(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Root,
            &named,
            false,
        )
        .await
        .unwrap();
    device
        .save(block, &TextBlock::of("kept"), None)
        .await
        .unwrap();
    let key = device.known_summary(block).unwrap().key.unwrap();
    device.drain(|_| false).await.unwrap();
    assert!(device.unsent().iter().any(|unsent| unsent.block == block));
    device.write_waiting().unwrap();
    drop(device);
    let damaged = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "UPDATE refs SET value = X'ff' WHERE kind IN (?1, ?2) AND instr(key, ?3) > 0",
            rusqlite::params![
                refs::Table::Key.code(),
                refs::Table::Wrap.code(),
                key.as_bytes()
            ],
        )
        .unwrap();
    assert!(damaged > 1);

    let device = harness.offline(&owner, &file.open(), &store);
    assert!(device.keys().has(key));
    harness.stop().await;
}
