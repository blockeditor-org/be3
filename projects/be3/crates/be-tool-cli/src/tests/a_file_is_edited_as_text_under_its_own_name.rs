use be_block_content::blob::Blob;
use be_type_workspace::{FileContent, FileHeader};

use super::*;

/// `be BLOCK edit` takes any block whose plain file is text, and leaves the file named as it was.
#[tokio::test]
async fn a_file_is_edited_as_text_under_its_own_name() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let home = workspace(tracker.peer(), "Files").await;
    let made = async |block_type: Uuid| {
        let block = Uuid::now_v7();
        let (parent, named) = (BlockParent::Block(home), BlockMetadata::named("Shared"));
        let peer = tracker.peer();
        peer.create_block(block, block_type, parent, &named, false)
            .await
            .unwrap();
        block
    };
    let file = async |name: &str, media_type: &str, bytes: &[u8]| {
        let header = FileHeader {
            source_name: name.to_owned(),
            media_type: media_type.to_owned(),
            ..FileHeader::default()
        };
        let block = made(FileContent::CONTENT_TYPE).await;
        let content: FileContent = Blob::new(header, bytes.to_vec());
        tracker.peer().save(block, &content, None).await.unwrap();
        block
    };

    let notes = file("Cargo.toml", "application/toml", b"one = 1\n").await;
    let base = tracker
        .plain_text(notes, FileContent::CONTENT_TYPE)
        .await
        .unwrap();
    assert_eq!(
        (base.text.as_str(), base.extension.as_str()),
        ("one = 1\n", "toml")
    );
    tracker
        .rewrite_text(notes, FileContent::CONTENT_TYPE, &base.text, "one = 2\n")
        .await
        .unwrap();
    let edited = tracker
        .plain_text(notes, FileContent::CONTENT_TYPE)
        .await
        .unwrap();
    assert_eq!(
        (
            edited.text.as_str(),
            edited.name.as_str(),
            edited.extension.as_str()
        ),
        ("one = 2\n", "Cargo.toml", "toml")
    );

    let refused = async |block: Uuid, block_type: Uuid| {
        let read = tracker.plain_text(block, block_type).await;
        read.expect_err("it is no text")
    };
    let picture = file("dot.png", "image/png", &[0x89, 0xff]).await;
    assert_eq!(
        refused(picture, FileContent::CONTENT_TYPE).await,
        "this block's plain file is not text"
    );
    let empty = made(FileContent::CONTENT_TYPE).await;
    assert_eq!(
        refused(empty, FileContent::CONTENT_TYPE).await,
        "this block holds no file yet"
    );
    let counter = be_type_example_counter::CounterContent::CONTENT_TYPE;
    assert_eq!(
        refused(made(counter).await, counter).await,
        "this block has no plain-file form"
    );
    let text = be_type_text::TextContent::CONTENT_TYPE;
    let page = tracker.plain_text(made(text).await, text).await.unwrap();
    assert_eq!(page.text, "");
    harness.stop().await;
}
