use super::*;

use crate::transfer::{SavedBlock, renumber};
use be_block_content::{BlockContent, BlockMetadata};
use be_block_model::BlockRef;
use be_type_workspace::{Folder, FolderContent, FolderEntry};

#[test]
fn a_folder_too_large_for_one_part_imports_with_its_new_ids() {
    let folder = Uuid::now_v7();
    let elsewhere: Vec<Uuid> = (1..6_000).map(Uuid::from_u128).collect();
    let inside = Uuid::now_v7();
    let entries = elsewhere.iter().chain([&inside]).map(|child| FolderEntry {
        block: BlockRef(*child),
    });
    let listed = FolderContent::new(&Folder {
        entries: entries.collect(),
    });
    let saved = |id, parent, content: Option<&FolderContent>| SavedBlock {
        id,
        block_type: FolderContent::CONTENT_TYPE,
        parent,
        metadata: BlockMetadata::named("Folder"),
        references: content.map_or(Vec::new(), FolderContent::references),
        content: content.map(FolderContent::encode),
        log: Vec::new(),
    };
    let blocks = renumber(vec![
        saved(folder, None, Some(&listed)),
        saved(inside, Some(0), None),
    ]);

    let content = blocks[0].content.as_ref().expect("the folder has content");
    let read = FolderContent::decode(content).expect("the folder reads back");
    let mut expected = elsewhere;
    expected.push(blocks[1].id);
    let mut references = read.references();
    references.sort();
    expected.sort();
    assert_eq!(references, expected);
    assert_ne!(blocks[1].id, inside);
}
