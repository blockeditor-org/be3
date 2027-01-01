use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::be_block_content::{BlockContent, SETTINGS};

use super::*;

const MARKS: [&str; 13] = [
    "try-again",
    "review",
    "restore",
    "move",
    "unread",
    "access",
    "link",
    "share",
    "settings",
    "tag",
    "tags",
    "sorted",
    "generated",
];

pub(super) fn marks(fixture: &Fixture, block: Uuid) -> Vec<&'static str> {
    let shown = |mark: &&str| fixture.test.shown(&format!("file-tree.{block}.{mark}"));
    MARKS.into_iter().filter(|mark| shown(&mark)).collect()
}

/// The most pressing of them: what else there is to say is in Inspect.
#[test]
fn a_row_says_at_most_two_things_of_its_block() {
    let text = Uuid::from_u128(7);
    let folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let block = |id, name| {
        let mut block = named_block(id, text, folder.id, name);
        block.sets_access = true;
        block
            .metadata
            .insert(&SETTINGS, &BlockRef(Uuid::from_u128(9)));
        block
    };
    let mut talk = block(10, "Talk");
    talk.unread = 3;
    talk.access = AccessLevel::View;
    let mut own = block(11, "Packing list");
    own.access = AccessLevel::Manage;
    let mut linked = block(12, "Lives elsewhere");
    linked.parent = Some(BlockParent::Block(MY_FILES));
    linked.access = AccessLevel::Manage;
    let (talk_id, own_id, linked_id) = (talk.id, own.id, linked.id);
    let inside = vec![talk, own, linked];
    let mut fixture = page(folder, inside.clone());
    fixture.settle();
    assert_eq!(marks(&fixture, talk_id), ["unread", "access"]);
    assert_eq!(marks(&fixture, own_id), ["share", "settings"]);
    assert_eq!(marks(&fixture, linked_id), ["link", "share"]);
    fixture
        .test
        .snapshot("a_row_says_at_most_two_things_of_its_block");

    let mut fixture = section_page(FilesSection::Unfiled, inside, false);
    fixture.settle();
    assert_eq!(marks(&fixture, own_id), ["move", "share"]);
    fixture
        .test
        .snapshot("a_row_of_unfiled_has_move_and_says_where_its_block_is_used");
}
