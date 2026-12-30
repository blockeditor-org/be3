use super::*;

use be_block_content::be_block_model::BlockRef;
use be_block_content::{BlockMetadata, ChildChange, LiveEdit, metadata};
use be_block_graph::{BlockParent, SETTINGS_TYPE};
use be_type_workspace::{FolderContent, WorkspaceContent};

/// A workspace someone shares holds a diary only they read: a copy cannot take it along, and says
/// so.
#[test]
fn a_copy_says_that_it_links_to_what_the_account_cannot_open() {
    let harness = Harness::start();
    let shared = SharedWorkspace::new(&harness, false);
    copied(shared.block, BlockParent::Root).expect("all of it is copied");
    assert_eq!(notices_about("The copy of"), [""; 0]);

    let [settings, diary] = [(); 2].map(|()| Uuid::now_v7());
    let mut names = BlockMetadata::default();
    names.insert(&metadata::SETTINGS, &BlockRef(diary));
    let unnamed = BlockMetadata::default();
    let mut content = WorkspaceContent::default();
    let listed = content.child_operations(ChildChange::Add(settings), 1);
    for edit in listed.expect("a workspace lists what is added") {
        content.apply(&edit);
    }
    let (peer, folder) = (&shared.peer, FolderContent::CONTENT_TYPE);
    shared.runtime.block_on(async {
        for (block, kind, parent, metadata, owner_only) in [
            (settings, SETTINGS_TYPE, shared.block, names, false),
            (diary, folder, settings, unnamed, true),
        ] {
            let parent = BlockParent::Block(parent);
            let made = peer.create_block(block, kind, parent, &metadata, owner_only);
            made.await.expect("it is made");
        }
        let head = peer.summary(shared.block).await.expect("it is there").head;
        let saved = peer.save(shared.block, &content, head);
        saved.await.expect("it is saved");
    });
    copied(shared.block, BlockParent::Root).expect("the rest of it is copied");
    assert!(noticed("The copy of").ends_with("which you can't open."));
}
