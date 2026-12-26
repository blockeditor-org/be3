use super::*;
use be_block_content::{THUMBNAIL, be_block_model::BlockRef};

#[tokio::test]
async fn a_thumbnail_is_never_a_file() {
    // A block its parent holds by its metadata, as a thumbnail is, is no file of its own, even
    // under a folder and named like one.
    let harness = Harness::start().await;
    let peer = harness.peer().await;
    let code = workspace(&peer).await;
    text_block(&peer, code, "notes.md", "kept\n").await;
    let thumbnail = Uuid::now_v7();
    peer.create_block(
        thumbnail,
        be_block_graph::THUMBNAIL_TYPE,
        BlockParent::Block(code),
        &BlockMetadata::named("picture.png"),
        false,
    )
    .await
    .unwrap();
    peer.define(code, |metadata| {
        metadata.insert(&THUMBNAIL, &BlockRef(thumbnail));
    })
    .await
    .unwrap();

    let checkout = harness.checkout("checkout");
    let report = sync(&peer, &checkout, code).await;
    assert_eq!(read(&checkout, "notes.md"), "kept\n");
    assert!(!checkout.join("picture.png").exists(), "{report}");
    let unexported =
        std::fs::read_to_string(checkout.join(".be/unexported.txt")).unwrap_or_default();
    assert!(!unexported.contains("picture.png"), "{unexported}");
    let errors = std::fs::read_to_string(checkout.join(crate::ERRORS_FILE)).unwrap_or_default();
    assert!(!errors.contains("picture.png"), "{errors}");
}
