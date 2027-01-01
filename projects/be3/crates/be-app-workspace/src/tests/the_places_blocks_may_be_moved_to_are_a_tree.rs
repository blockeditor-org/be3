use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockParent, MovedBlock, NamedBlock};
use be_type_workspace::{FolderContent, WorkspaceContent};

use super::*;
use crate::picker::places::places;

/// Workspaces come first in their order and then what is shared with the account alone, each place
/// with those in it by name. Left out are the blocks moved and all in them, another person's own
/// files, and what can't be added to, unless a place within it can.
#[test]
fn the_places_blocks_may_be_moved_to_are_a_tree() {
    let id = Uuid::from_u128;
    let named = |place: u128, name: &str, parent: Option<BlockParent>, can_edit: bool| NamedBlock {
        block_id: id(place),
        block_type: match parent {
            Some(BlockParent::Root) => WorkspaceContent::CONTENT_TYPE,
            _ => FolderContent::CONTENT_TYPE,
        },
        name: name.to_owned(),
        parent,
        folders: Vec::new(),
        can_edit,
    };
    let within = |parent: u128| Some(BlockParent::Block(id(parent)));
    let root = Some(BlockParent::Root);
    let all = [
        named(1, "Team", root, true),
        named(2, "My files", root, true),
        named(3, "Somebody's files", root, true),
        named(4, "read only", within(2), false),
        named(5, "Recipes", within(2), true),
        named(6, "house move", within(2), true),
        named(7, "Kept", within(4), true),
        named(8, "Old", within(4), false),
        named(9, "Older", within(8), false),
        named(10, "Moved", within(1), true),
        named(11, "In what is moved", within(10), true),
        named(12, "Shared alone", within(99), true),
        named(13, "Shared to read", None, false),
    ];
    let from = |from: u128, block: u128| MovedBlock {
        block_id: id(block),
        from: BlockParent::Block(id(from)),
        linked: false,
    };
    // What is asked for leaves the blocks moved out already.
    let listed: Vec<_> = all
        .iter()
        .filter(|it| it.block_id != id(10))
        .cloned()
        .collect();
    for listed in [&listed[..], &all] {
        let found = places(listed, &[id(2), id(1)], &[from(1, 10), from(6, 20)]);
        let found: Vec<_> = found
            .iter()
            .map(|it| (it.name.as_str(), it.depth, it.here, it.can_add))
            .collect();
        assert_eq!(
            found,
            [
                ("My files", 0, false, true),
                ("house move", 1, true, true),
                ("read only", 1, false, false),
                ("Kept", 2, false, true),
                ("Recipes", 1, false, true),
                ("Team", 0, true, true),
                ("Shared alone", 0, false, true),
            ]
        );
    }
}
