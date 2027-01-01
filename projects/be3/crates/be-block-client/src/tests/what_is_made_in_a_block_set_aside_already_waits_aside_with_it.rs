use be_type_text::TextContent;

use super::*;

/// What is made in a block whose creation was set aside before is kept and set aside with it. No
/// server has the log of that one to judge it by.
#[tokio::test]
async fn what_is_made_in_a_block_set_aside_already_waits_aside_with_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let [top, parent, kept, made] = std::array::from_fn(|_| Uuid::now_v7());
    let make = async |block, kind, above, name| {
        let named = be_block_content::BlockMetadata::named(name);
        owner.keep_creation(block, kind, above, &named, false).await
    };
    let folder = be_type_workspace::FolderContent::CONTENT_TYPE;
    let refused = "n".repeat(70 * 1024);
    make(top, folder, BlockParent::Root, refused).await.unwrap();
    let below = BlockParent::Block(top);
    make(parent, folder, below, "Folder".to_owned())
        .await
        .unwrap();
    owner.drain(|_| false).await.unwrap();
    assert!(
        !owner.creating(parent) && owner.uncreated(parent),
        "set aside"
    );

    let below = BlockParent::Block(parent);
    make(kept, TextContent::CONTENT_TYPE, below, "Note".to_owned())
        .await
        .expect("it is kept");
    let named = be_block_content::BlockMetadata::named("Other note");
    owner
        .create_block(made, TextContent::CONTENT_TYPE, below, &named, false)
        .await
        .expect("it is kept too, not sent");
    owner.drain(|_| false).await.unwrap();
    assert_eq!(owner.pending().operations, 0);
    for child in [kept, made] {
        assert!(owner.unsent().iter().any(|unsent| unsent.block == child));
    }

    let restored = owner.restore_unsent(top).unwrap();
    assert_eq!(restored, vec![top, parent, kept, made]);

    harness.stop().await;
}
