use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{AccessLevel, ChildContent, PickPurpose};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;

const PARENT: Uuid = Uuid::from_u128(3);

/// What of `names` the page's menu offers, and why not now.
fn offered(fixture: &Fixture) -> Vec<(String, String)> {
    let ids = fixture.test.menu_ids();
    let own = ids.iter().filter_map(|id| {
        let name = id.strip_prefix("file-tree.container.")?;
        let action = fixture.test.menu_entry(id);
        assert_eq!(action.enabled, action.why.is_empty(), "{name}");
        Some((name.to_owned(), action.why))
    });
    own.collect()
}

/// Its page, the folder it is in open to be changed or not.
fn page_of(block_type: Uuid, block: Uuid, parent: BlockParent, holds: AccessLevel) -> Fixture {
    let mut info = be_sdk_beui::BlockInfo::new(block, block_type, parent);
    info.set_name("Projects");
    info.access = AccessLevel::Manage;
    let mut fixture = page(info, Vec::new());
    let mut holder = named_block(3, FolderContent::CONTENT_TYPE, MY_FILES, "Outer");
    holder.access = holds;
    let query = be_sdk_beui::BlockQuery::Block(PARENT);
    fixture.host.set_blocks(query, vec![holder]);
    fixture.settle();
    fixture
}

#[test]
fn a_pages_menu_does_to_its_block_what_its_rows_does() {
    const FOLDER: Uuid = FolderContent::CONTENT_TYPE;
    const WORKSPACE: Uuid = WorkspaceContent::CONTENT_TYPE;
    let folder = Uuid::from_u128(2);
    let inside = BlockParent::Block(PARENT);
    let free = |names: &[&str]| -> Vec<(String, String)> {
        let names = names.iter().map(|name| (*name).to_owned());
        names.map(|name| (name, String::new())).collect()
    };

    let mut fixture = page_of(FOLDER, folder, inside, AccessLevel::Manage);
    let all = ["rename", "move", "share", "settings", "delete"];
    assert_eq!(offered(&fixture), free(&all));
    fixture.test.pick_menu("file-tree.container.move");
    fixture.settle();
    let picker = fixture.test.placed_picker().expect("Move asks where to");
    let ChildContent::Picker { filter, .. } = picker.content else {
        unreachable!("placed_picker finds a picker")
    };
    let PickPurpose::Move(moved) = filter.purpose else {
        panic!("it asks for a place to move to");
    };
    assert_eq!((moved[0].block_id, moved[0].from), (folder, inside));
    fixture.test.answer_picker(Ok(None));
    fixture.settle();
    fixture.asked();
    fixture.test.pick_menu("file-tree.container.delete");
    fixture.settle();
    let delete = BlockCommand::Delete {
        change: Uuid::nil(),
        block_type: FOLDER,
        source: inside,
    };
    assert_eq!(fixture.asked(), [(folder, delete)], "out of where it lives");

    let fixture = page_of(FOLDER, folder, inside, AccessLevel::View);
    let why = "You can\u{2019}t change where it is";
    let kept = free(&all).into_iter().map(|(name, free)| {
        let stays = name == "move" || name == "delete";
        (name, if stays { why.to_owned() } else { free })
    });
    assert_eq!(offered(&fixture), kept.collect::<Vec<_>>());

    let team = page_of(WORKSPACE, folder, BlockParent::Root, AccessLevel::Manage);
    assert_eq!(
        offered(&team),
        free(&["rename", "share", "settings", "delete"]),
        "a workspace stays at the top"
    );
    let host = Host::default();
    let mine = be_sdk_beui::be_block::my_files(host.organization_id(), host.account_id());
    let mine = page_of(WORKSPACE, mine, BlockParent::Root, AccessLevel::Manage);
    assert_eq!(
        offered(&mine),
        free(&["rename", "share", "settings"]),
        "My files would only come back"
    );
}
