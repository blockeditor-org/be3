use super::*;

use crate::transfer::{SavedBlock, renumber};
use be_block_content::{ARTIFACT, ARTIFACT_MADE, Artifact};

/// An image a canvas makes, copied without the canvas, is the person's own to edit: the canvas
/// would write over it. One in a folder copied with it goes on following the canvas.
#[test]
fn a_copied_artifact_follows_only_a_source_copied_with_it() {
    let source = Uuid::now_v7();
    let artifact = |parent| {
        let mut metadata = BlockMetadata::named("Export");
        let made = Artifact {
            source: source.into(),
            source_type: ImageContent::CONTENT_TYPE,
            exporter: "png".to_owned(),
            settings: Vec::new(),
            rest: Default::default(),
        };
        metadata.insert(&ARTIFACT, &made);
        metadata.put(&ARTIFACT_MADE, Some(&Default::default()));
        SavedBlock {
            id: Uuid::now_v7(),
            block_type: ImageContent::CONTENT_TYPE,
            parent,
            metadata,
            references: Vec::new(),
            content: None,
            log: Vec::new(),
        }
    };
    let copied = renumber(vec![artifact(None), artifact(Some(0))]);
    let follows = |block: &SavedBlock| {
        let source = block.metadata.get(&ARTIFACT).map(|made| *made.source);
        (source, block.metadata.contains(&ARTIFACT_MADE))
    };
    assert_eq!(follows(&copied[0]), (None, false));
    assert_eq!(follows(&copied[1]), (Some(source), true));
}
