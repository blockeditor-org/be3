use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

#[test]
fn the_picker_never_offers_a_deleted_block_to_link() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let (space, kept, folder, inside) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let store = fixture.test.store();
    let mut team = BlockInfo::new(space, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    team.references = vec![kept, folder, inside];
    store.add_block(team);
    let mut notes = BlockInfo::new(kept, SHOWN_TYPE, BlockParent::Block(space));
    notes.set_name("Notes");
    store.add_block(notes);
    let mut deleted = BlockInfo::new(
        folder,
        FolderContent::CONTENT_TYPE,
        BlockParent::Block(space),
    );
    deleted.set_name("Old notes");
    deleted.deleted = true;
    store.add_block(deleted);
    let mut draft = BlockInfo::new(inside, SHOWN_TYPE, BlockParent::Block(space));
    draft.set_name("Draft");
    draft.deleted = true;
    store.add_block(draft);

    let mut fixture = picking(&fixture, filter(), BlockParent::Block(space));
    fixture.settle();

    assert!(fixture.test.shown(&format!("picker.folder.{kept}")));
    for gone in [folder, inside] {
        assert!(
            !fixture.test.shown(&format!("picker.folder.{gone}")),
            "what is deleted is not offered"
        );
    }
}
