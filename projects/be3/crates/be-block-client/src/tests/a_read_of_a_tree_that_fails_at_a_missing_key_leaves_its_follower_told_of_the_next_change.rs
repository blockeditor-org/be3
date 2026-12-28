use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Event;
use be_block_content::BlockMetadata;
use be_block_protocol::Page;
use be_server::limits::MAX_METADATA_BYTES;
use be_type_text::TextContent;

/// The keys of what the first of several pages brings cannot be read. The tree is read to its
/// end all the same: the server tells nothing more of it while it takes a read to be under way.
#[tokio::test]
async fn a_read_of_a_tree_that_fails_at_a_missing_key_leaves_its_follower_told_of_the_next_change()
{
    let harness = Harness::start().await;
    let author = harness.owner("archivist@example.com").await;
    let workspace = workspace(&author, "Archive").await;
    let name_bytes = MAX_METADATA_BYTES - 1024;
    let create = async |name: &str| {
        author
            .create_block(
                Uuid::now_v7(),
                TextContent::CONTENT_TYPE,
                BlockParent::Block(workspace),
                &BlockMetadata::named(name),
                false,
            )
            .await
            .unwrap();
    };
    for index in 0..be_block_protocol::MAX_FRAME_BYTES / name_bytes + 2 {
        create(&format!("{index:>name_bytes$}")).await;
    }

    let reader = harness.second(&author).await;
    let mut events = reader.connection().subscribe();
    let (lying, pages) = (
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicBool::new(false)),
    );
    let (lies, several) = (Arc::clone(&lying), Arc::clone(&pages));
    harness.server.lie(author.account(), move |page| {
        if !lies.load(Ordering::SeqCst) {
            return;
        }
        match page {
            Page::Tree(changed) => {
                several.fetch_or(changed.next.is_some(), Ordering::SeqCst);
                for summary in &mut changed.summaries {
                    summary.key = Some(Uuid::from_u128(7));
                }
            }
            Page::Keys(_) => *page = Page::Summaries(Vec::new()),
            _ => {}
        }
    });
    let read = reader.changed_since(workspace, 0).await;
    assert!(read.is_err(), "the keys could not be read");
    assert!(pages.load(Ordering::SeqCst), "it takes several pages");
    lying.store(false, Ordering::SeqCst);

    create("the next change").await;
    loop {
        if let Event::TreeAdvanced { entry, .. } = events.recv().await.unwrap()
            && entry == workspace
        {
            break;
        }
    }

    harness.stop().await;
}
