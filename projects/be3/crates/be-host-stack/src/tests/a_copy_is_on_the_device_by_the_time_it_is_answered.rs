use super::*;

use be_block_graph::BlockParent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;

/// With the server gone, a folder of notes is copied, and the app ends as a crash would the moment
/// the copy is answered: whoever names it then names a block that is there, with all in it.
#[test]
fn a_copy_is_on_the_device_by_the_time_it_is_answered() {
    const NOTES: usize = 100;
    let mut tree = OfflineTree::start();
    tree.leave();
    let folder = Uuid::now_v7();
    let named = be_block_content::BlockMetadata::named;
    let (folders, texts) = (FolderContent::CONTENT_TYPE, TextContent::CONTENT_TYPE);
    create(
        folder,
        folders,
        BlockParent::Root,
        named("Notes"),
        None,
        false,
    );
    for n in 0..NOTES {
        let text = TextBlock::of(&format!("note {n}")).written();
        let within = BlockParent::Block(folder);
        create(
            Uuid::now_v7(),
            texts,
            within,
            named("Note"),
            Some(text),
            false,
        );
    }
    let copying = crate::copy_alone(folder);
    let (copy, _) = crate::wait_until("copied the folder", |_| copying.answer())
        .expect("what this device holds is copied offline");
    crash();
    platform::wait_for_stopped();

    tree.connect();
    ask_for(vec![Query::Block(copy), Query::Children(copy)]);
    wait_until("listed the copy", |shared| {
        shared.graph.ready(Query::Children(copy))
    });
    assert_eq!(query(Query::Children(copy)).len(), NOTES);
}
