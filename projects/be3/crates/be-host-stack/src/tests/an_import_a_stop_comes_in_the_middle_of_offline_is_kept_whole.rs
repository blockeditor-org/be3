use super::*;

use be_block_client::transfer::SavedBlock;
use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;

/// An import goes on over many steps, and with the server gone nothing it makes is waited for
/// but this device's keeping it: a stop meanwhile waits for that, or the rest would be lost. Nothing
/// is told as lost.
#[test]
fn an_import_a_stop_comes_in_the_middle_of_offline_is_kept_whole() {
    const NOTES: usize = 1_000;
    let mut tree = OfflineTree::start();
    tree.leave();
    let saved = |parent, block_type, content, name: &str| SavedBlock {
        id: Uuid::now_v7(),
        block_type,
        parent,
        metadata: be_block_content::BlockMetadata::named(name),
        references: Vec::new(),
        content,
        log: Vec::new(),
    };
    let mut blocks = vec![saved(None, FolderContent::CONTENT_TYPE, None, "Imported")];
    blocks.extend((0..NOTES).map(|n| {
        let text = TextBlock::of(&format!("note {n}")).encode();
        saved(Some(0), TextContent::CONTENT_TYPE, Some(text), "Note")
    }));
    let file = be_block_client::transfer::encode(blocks);
    let (folder, _) = import(&file, BlockParent::Root, None).expect("the file imports");
    // At once: a flush first could be answered after the import.
    stop_now();
    platform::wait_for_stopped();
    assert_eq!(notices_about("imported"), Vec::<String>::new());

    tree.connect();
    ask_for(vec![Query::Block(folder), Query::Children(folder)]);
    wait_until("listed the imported folder", |shared| {
        shared.graph.ready(Query::Children(folder))
    });
    assert_eq!(query(Query::Children(folder)).len(), NOTES);
    let note = query(Query::Children(folder))[NOTES - 1].id;
    open(note, TextContent::CONTENT_TYPE);
    wait_until("opened the last note", |shared| {
        text_of(shared, note) == Some(format!("note {}", NOTES - 1))
    });
}
