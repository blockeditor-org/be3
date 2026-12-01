use be_sdk_beui::{BlockCommand, DropAction};

use super::*;

/// A block carried in from outside the files (a tab, a card) lands only in a folder, which it
/// moves into, or is linked from with the link modifier.
#[test]
fn a_block_carried_in_from_elsewhere_drops_into_a_folder_row() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let listed = folder_of(&mut fixture, 4, "Folder", Vec::new());
    let notes = named_block(5, PLAIN, MY_FILES, "Notes");
    my_files(&mut fixture, vec![listed.clone(), notes.clone()]);
    fixture.settle();
    fixture.test.take_block_commands();
    let carried = Uuid::from_u128(9);

    assert_eq!(
        fixture.carry(carried, PLAIN, fixture.row(notes.id).center()),
        Some(false),
        "a block that holds nothing takes no drop"
    );
    let folder = fixture.row(listed.id).center();
    assert_eq!(
        fixture.carry(carried, PLAIN, folder),
        Some(true),
        "a folder takes it"
    );
    fixture.test.snapshot("a_block_carried_in_from_elsewhere_over_a_folder_row");
    fixture.test.drag_block(folder, carried, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            carried,
            BlockCommand::Place {
                block_type: PLAIN.into_bytes(),
                parent: listed.id.into_bytes(),
                linked: false,
            }
        )],
        "dropped, it is placed in the folder"
    );
    fixture
        .test
        .drag_block_as(folder, notes.id, PLAIN, true, DropAction::Reference);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            notes.id,
            BlockCommand::Place {
                block_type: PLAIN.into_bytes(),
                parent: listed.id.into_bytes(),
                linked: true,
            }
        )],
        "with the link modifier it is linked from the folder and stays where it was"
    );

    fixture.test.drag_block(folder, notes.id, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            notes.id,
            BlockCommand::Move {
                block_type: PLAIN.into_bytes(),
                source: be_sdk_beui::BlockParent::Block(MY_FILES).encode(),
                destination: listed.id.into_bytes(),
                is_reference: false,
            }
        )],
        "a block from another folder moves out of it"
    );

    let mut loose = be_sdk_beui::BlockInfo::new(
        Uuid::from_u128(11),
        PLAIN,
        be_sdk_beui::BlockParent::Root,
    );
    loose.set_name("Loose");
    let files = files_workspace(&fixture.host, &[listed.clone(), notes.clone()]);
    fixture
        .host
        .set_blocks(be_sdk_beui::BlockQuery::Roots, vec![files, loose.clone()]);
    fixture.settle();
    fixture.test.drag_block(folder, loose.id, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            loose.id,
            BlockCommand::Move {
                block_type: PLAIN.into_bytes(),
                source: be_sdk_beui::BlockParent::Root.encode(),
                destination: listed.id.into_bytes(),
                is_reference: false,
            }
        )],
        "a block at the top moves out of it too, rather than being linked from both places"
    );
}
