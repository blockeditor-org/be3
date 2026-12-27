use be_sdk_beui::BlockCommand;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_type_workspace::FolderContent;

use super::*;

/// Shown as icons, a folder's tiles take a paste as its rows do: from a tile's menu, and with
/// the keyboard on a tile.
#[test]
fn a_folder_shown_as_icons_takes_a_paste_on_its_tiles() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let outer = Uuid::from_u128(4);
    let note = named_block(5, PLAIN, outer, "Note");
    let inbox = named_block(6, FolderContent::CONTENT_TYPE, outer, "Inbox");
    let listed = folder_of(&mut fixture, 4, "Outer", vec![note.clone(), inbox.clone()]);
    let copied = named_block(9, PLAIN, MY_FILES, "Copied");
    my_files(&mut fixture, vec![listed, copied.clone()]);
    fixture.settle();
    fixture.test.click(format!("file-tree.{outer}.row"));
    fixture.host.set_blocks(
        be_sdk_beui::BlockQuery::References(outer),
        vec![note.clone(), inbox.clone()],
    );
    fixture.settle();
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Large icons");
    fixture.test.take_requests();
    fixture.asked();

    paste_into_folder(&mut fixture, inbox.id, copied.id, None);
    assert_eq!(
        fixture.asked(),
        vec![(
            copied.id,
            BlockCommand::Place {
                change: [0; 16],
                block_type: PLAIN.into_bytes(),
                parent: BlockParent::Block(inbox.id).encode(),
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
        vec![be_sdk_beui::BlockParent::Block(inbox.id).encode()],
        "a paste with the keyboard on the folder's tile goes into it"
    );
}
