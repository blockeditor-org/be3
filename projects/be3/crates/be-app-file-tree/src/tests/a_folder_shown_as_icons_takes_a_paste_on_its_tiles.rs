use be_sdk_beui::BlockCommand;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_type_workspace::FolderContent;

use super::*;

/// Shown as icons, a folder's tiles take a paste as its rows do: from a tile's menu, and with
/// the keyboard on a tile.
#[test]
fn a_folder_shown_as_icons_takes_a_paste_on_its_tiles() {
    let outer = Uuid::from_u128(4);
    let note = named_block(5, PLAIN, outer, "Note");
    let inbox = named_block(6, FolderContent::CONTENT_TYPE, outer, "Inbox");
    let listed = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "Outer");
    let copied = named_block(9, PLAIN, MY_FILES, "Copied");
    let mut fixture = page(listed, vec![note.clone(), inbox.clone()]);
    fixture.show_as("large-icons");
    fixture.test.take_requests();
    fixture.asked();

    paste_into_folder(&mut fixture, inbox.id, copied.id, None, false);
    assert_eq!(
        fixture.asked(),
        vec![(
            copied.id,
            BlockCommand::Place {
                change: Uuid::nil(),
                block_type: PLAIN,
                parent: BlockParent::Block(inbox.id),
                linked: true,
            }
        )],
        "Paste from a folder tile's menu places the copy there"
    );

    fixture.test.click(format!("file-tree.{}.row", note.id));
    fixture.settle();
    fixture.test.key(Key::ArrowRight, Modifiers::NONE);
    fixture.settle();
    let clip = be_sdk_beui::beui::clipboard::Blocks {
        blocks: vec![be_sdk_beui::beui::clipboard::ClipBlock {
            id: copied.id,
            organization: None,
            block_type: PLAIN,
            title: "Copied".to_owned(),
            listed_in: None,
        }],
    };
    fixture.test.step(vec![Input::Paste(
        be_sdk_beui::beui::clipboard::ClipFormat::to_item(&clip),
    )]);
    fixture.settle();
    let parents: Vec<_> = fixture
        .test
        .take_requests()
        .into_iter()
        .filter_map(|call| match call {
            be_sdk_test::HostCall::PasteBlocks { parent, .. } => Some(parent),
            _ => None,
        })
        .collect();
    assert_eq!(
        parents,
        vec![be_sdk_beui::BlockParent::Block(inbox.id)],
        "a paste with the keyboard on the folder's tile goes into it"
    );
}
