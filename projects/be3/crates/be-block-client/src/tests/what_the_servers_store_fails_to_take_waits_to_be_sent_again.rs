use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;

use super::*;

/// A store that fails, as a busy one does, says nothing of what it was sent: a block made, moved
/// or named meanwhile waits, rather than be set aside or put back.
#[tokio::test]
async fn what_the_servers_store_fails_to_take_waits_to_be_sent_again() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let [folder, moved, made] = std::array::from_fn(|_| Uuid::now_v7());
    let make = async |block, kind, name| {
        let named = be_block_content::BlockMetadata::named(name);
        let made = owner.keep_creation(block, kind, BlockParent::Root, &named, false);
        made.await.unwrap();
    };
    make(folder, FolderContent::CONTENT_TYPE, "Folder").await;
    make(moved, TextContent::CONTENT_TYPE, "Old name").await;
    owner.drain(|_| false).await.unwrap();

    let database = harness.database();
    make(made, TextContent::CONTENT_TYPE, "Made").await;
    let edit = owner.save(made, &TextBlock::of("kept"), None).await;
    edit.expect("an edit waits behind the creation");
    owner.keep_move(moved, BlockParent::Block(folder)).unwrap();
    // It waits behind the move.
    let renamed = owner.define(moved, |metadata| {
        metadata.insert(&be_block_content::NAME, &"New name".to_owned());
    });
    renamed.await.unwrap();
    for (failing, waiting) in [
        (&["INSERT", "UPDATE OF parent_id"][..], 4),
        (&["UPDATE OF metadata"][..], 2),
    ] {
        for (at, change) in failing.iter().enumerate() {
            let fails = format!(
                "CREATE TRIGGER busy{at} BEFORE {change} ON blocks
                 BEGIN SELECT RAISE(ABORT, 'busy'); END"
            );
            database.execute_batch(&fails).unwrap();
        }
        let drained = owner.drain(|_| false).await.unwrap();
        assert_eq!(
            owner.pending().operations,
            waiting,
            "{failing:?}: {drained:?}"
        );
        assert!(owner.unsent().is_empty(), "{failing:?}: {drained:?}");
        for at in 0..failing.len() {
            let passes = format!("DROP TRIGGER busy{at}");
            database.execute_batch(&passes).unwrap();
        }
    }

    owner.drain(|_| false).await.unwrap();
    assert_eq!(owner.pending().operations, 0);
    assert_eq!(text(&owner, made).await, "kept");
    let summary = owner.summary(moved).await.unwrap();
    assert_eq!(summary.parent, Some(BlockParent::Block(folder)));
    let name = owner.metadata(&summary).unwrap().name();
    assert_eq!(name, Some("New name".to_owned()));

    harness.stop().await;
}
