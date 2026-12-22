use be_block_protocol::ErrorCode;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// The server refuses one edit to a block it has. What this device made on that edit goes aside
/// with it, and says so; what it does next goes on the server's head, and is sent as any other:
/// a new name, text, and a move, whose block then stands as the server has it.
#[tokio::test]
async fn only_what_goes_on_a_refused_edit_is_set_aside_with_it() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let files = my_files(&owner).await;
    let folder = owner
        .create::<TextContent>(BlockParent::Block(files))
        .await
        .unwrap();
    let note = owner
        .create::<TextContent>(BlockParent::Block(files))
        .await
        .unwrap();
    let base = owner
        .save(note, &TextBlock::of("kept"), None)
        .await
        .unwrap()
        .published()
        .unwrap();

    let laptop = harness
        .device(&owner, &refs::RefsDb::memory(), &MemoryStore::new())
        .await;
    assert_eq!(text(&laptop, note).await, "kept");
    let named = |name: &str| {
        let name = name.to_owned();
        move |metadata: &mut be_block_content::BlockMetadata| {
            *metadata = be_block_content::BlockMetadata::named(name.clone());
        }
    };
    let refused = Drained::SetAside {
        block: note,
        why: crate::Aside::Refused(ErrorCode::InvalidRequest),
    };
    laptop
        .keep_definition(note, named(&"n".repeat(70 * 1024)))
        .await
        .unwrap();
    let on_refused = laptop.local_head(note).unwrap();
    laptop.keep_move(note, BlockParent::Block(folder)).unwrap();
    assert!(laptop.drain(|_| false).await.unwrap().contains(&refused));
    assert_eq!(laptop.local_head(note), Some(base));
    assert_eq!(
        owner.summary(note).await.unwrap().parent,
        Some(BlockParent::Block(folder)),
        "a move made before the refusal came is sent"
    );

    // Sealed on the refused edit before its maker heard of the refusal.
    laptop
        .save(note, &TextBlock::of("on the refused"), Some(on_refused))
        .await
        .unwrap();
    assert!(laptop.drain(|_| false).await.unwrap().contains(&refused));
    let commits = |peer: &Peer<_>| {
        peer.unsent()
            .iter()
            .map(|unsent| unsent.commits.len())
            .sum::<usize>()
    };
    assert_eq!(commits(&laptop), 2);

    laptop.keep_definition(note, named("Trip")).await.unwrap();
    laptop.keep_move(note, BlockParent::Block(files)).unwrap();
    laptop.drain(|_| false).await.unwrap();
    laptop
        .save(
            note,
            &TextBlock::of("written since"),
            laptop.local_head(note),
        )
        .await
        .unwrap();
    laptop.drain(|_| false).await.unwrap();

    let seen = owner.summary(note).await.unwrap();
    assert_eq!(seen.parent, Some(BlockParent::Block(files)));
    assert_eq!(text(&owner, note).await, "written since");
    assert_eq!(commits(&laptop), 2, "nothing made since is set aside");
    assert_eq!(laptop.pending().operations, 0);

    harness.stop().await;
}
