use super::*;

use crate::transfer::{SavedBlock, renumber};
use be_block_content::{BlockMetadata, NAME, THUMBNAIL};

#[test]
fn a_block_file_brings_no_thumbnail() {
    // The block's thumbnail is left out of the file, so the reference would name a block the
    // importer has not got: the imported block draws a thumbnail of its own.
    let mut metadata = BlockMetadata::named("Pictured");
    metadata.insert(&THUMBNAIL, &Uuid::now_v7().into());
    let blocks = renumber(vec![SavedBlock {
        id: Uuid::now_v7(),
        block_type: ImageContent::CONTENT_TYPE,
        parent: None,
        metadata,
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    }]);
    assert_eq!(blocks[0].metadata.get(&THUMBNAIL), None);
    assert_eq!(blocks[0].metadata.get(&NAME).as_deref(), Some("Pictured"));
}
