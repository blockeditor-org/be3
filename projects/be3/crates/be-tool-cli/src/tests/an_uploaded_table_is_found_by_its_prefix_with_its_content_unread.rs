use be_block_client::transfer::{SavedBlock, encode};

use super::*;

#[tokio::test]
async fn an_uploaded_table_is_found_by_its_prefix_with_its_content_unread() {
    let harness = Harness::start().await;
    let tracker = Tracker::new(harness.owner().await, sources());
    let mut metadata = BlockMetadata::named("Plants");
    metadata.insert(&be_block_content::ROW_PREFIX, &"PL".to_owned());
    // Of a type no app has, so nothing here could read its prefix in its content.
    let table = SavedBlock {
        id: Uuid::now_v7(),
        block_type: Uuid::from_u128(0x706c_616e_7473),
        parent: None,
        metadata,
        references: Vec::new(),
        content: Some(b"nothing be reads".to_vec()),
        log: Vec::new(),
    };
    let file = std::env::temp_dir().join(format!("be-plants-{}.block", Uuid::new_v4()));
    std::fs::write(&file, encode(vec![table])).unwrap();
    run(&tracker, &format!("upload {}", file.display()))
        .await
        .unwrap();
    std::fs::remove_file(&file).unwrap();

    let uploaded = tracker.find("Plants", |_| true).await.unwrap();
    assert_eq!(
        tracker.database_of_row("PL-7K3Q2M").await,
        Ok(uploaded.id),
        "the workspace's prefixes have it"
    );
    let listed = run(&tracker, "Tracker ls").await.unwrap();
    assert!(listed.contains("Plants  rows PL-"), "{listed}");
    harness.stop().await;
}
