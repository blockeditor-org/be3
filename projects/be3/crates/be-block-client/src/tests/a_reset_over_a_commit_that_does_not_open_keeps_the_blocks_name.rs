use be_type_text::TextContent;

use super::*;

/// The commit of a block's head does not open, which says its name too: a blank written over it
/// has the name as the server lists it.
#[tokio::test]
async fn a_reset_over_a_commit_that_does_not_open_keeps_the_blocks_name() {
    let harness = Harness::start().await;
    let owner = harness.owner("resetter@example.com").await;
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&owner, &refs, &store).await;
    let block = laptop.create::<TextContent>(BlockParent::Root).await;
    let block = block.unwrap();
    let blank = NewContent::of(&TextContent::default(), laptop.organization());
    let saved = laptop
        .force_update(block, TextContent::CONTENT_TYPE, &blank)
        .await;
    assert!(matches!(saved, Ok(Saved::Published(_))), "{saved:?}");
    laptop
        .define(block, |metadata| {
            metadata.defined = BlockMetadata::named("Plan").defined;
        })
        .await
        .expect("it is named");
    let head = laptop.remote_head(block).await.unwrap().expect("a head");
    drop(laptop);

    let store = Damaged {
        store,
        object: head.hash(),
    };
    let device = harness.device(&owner, &refs, &store).await;
    let damaged = device.load_head(block, head).await.map(|_| ());
    let error = damaged.expect_err("the commit does not open");
    assert_eq!(error.misread(), Some(be_block_content::Misread::Damaged));
    let saved = device
        .reset(block, TextContent::CONTENT_TYPE, Some(head), &blank)
        .await;
    let Ok(Saved::Published(reset)) = saved else {
        panic!("it reached the server: {saved:?}");
    };
    let read = device.metadata_of(block, reset).await.unwrap();
    assert_eq!(read.name().as_deref(), Some("Plan"));

    harness.stop().await;
}
