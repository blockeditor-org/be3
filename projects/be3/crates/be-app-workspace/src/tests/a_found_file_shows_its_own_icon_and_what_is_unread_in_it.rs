use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent, NamedBlock, Search, SearchResults};
use be_type_chat::ChatContent;
use be_type_workspace::WorkspaceContent;

use super::*;

/// A file found by its name looks as it does in its folder, and the list says that it is cut.
#[test]
fn a_found_file_shows_its_own_icon_and_what_is_unread_in_it() {
    let (mut fixture, _) = editor();
    let mut types = catalog();
    let mut chat = types.types[2].clone();
    chat.block_type = ChatContent::CONTENT_TYPE;
    chat.display_name = "Chat".to_owned();
    types.types.push(chat);
    fixture.test.catalog(types);
    let space = Uuid::new_v4();
    let folder = BlockParent::Block(space);
    let lunch = unread_chat(&mut fixture, folder, "Lunch", 2);
    let late = Uuid::new_v4();
    let mut team = BlockInfo::new(space, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    team.references = vec![lunch, late];
    fixture.test.store().add_block(team);
    let mut read = BlockInfo::new(late, SHOWN_TYPE, folder);
    read.set_intrinsic_name("Late budget".to_owned());
    fixture.test.store().add_block(read);
    let mut fixture = picking(&fixture, filter(), BlockParent::Unfiled);
    fixture.settle();
    let named = |block_id: Uuid, block_type: Uuid, name: &str| NamedBlock {
        block_id,
        block_type,
        name: name.to_owned(),
        parent: Some(folder),
        folders: vec!["Team space".to_owned()],
    };
    fixture.host.set_search(
        Search {
            text: "l".to_owned(),
            within: None,
            types: Vec::new(),
        },
        SearchResults {
            names: vec![
                named(lunch, ChatContent::CONTENT_TYPE, "Lunch"),
                named(late, SHOWN_TYPE, "Late budget"),
            ],
            more: true,
            searched: true,
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("l");
    fixture.settle();
    let unread = |block: Uuid| format!("picker.named.{block}.unread");
    assert!(fixture.test.shown(&unread(lunch)));
    assert!(!fixture.test.shown(&unread(late)));
    assert!(
        fixture.test.label("picker.told").contains("first 2"),
        "it says that there are others so named"
    );
    fixture
        .test
        .snapshot("a_found_file_shows_its_own_icon_and_what_is_unread_in_it");
}
