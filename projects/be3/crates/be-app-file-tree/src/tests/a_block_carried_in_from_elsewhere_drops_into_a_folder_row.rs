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
    fixture.asked();
    let carried = Uuid::from_u128(9);

    assert!(
        !fixture.arrive(carried, fixture.row(notes.id).center()),
        "a block that holds nothing takes no drop"
    );
    let folder = fixture.row(listed.id).center();
    assert!(fixture.arrive(carried, folder), "a folder takes it");
    fixture
        .test
        .snapshot("a_block_carried_in_from_elsewhere_over_a_folder_row");
    fixture.test.drag_block(folder, carried, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        vec![(
            carried,
            BlockCommand::Place {
                change: [0; 16],
                block_type: PLAIN.into_bytes(),
                parent: BlockParent::Block(listed.id).encode(),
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
        fixture.asked(),
        vec![(
            notes.id,
            BlockCommand::Place {
                change: [0; 16],
                block_type: PLAIN.into_bytes(),
                parent: BlockParent::Block(listed.id).encode(),
                linked: true,
            }
        )],
        "with the link modifier it is linked from the folder and stays where it was"
    );

    fixture.test.drag_block(folder, notes.id, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.asked(),
        vec![(
            notes.id,
            BlockCommand::Place {
                change: [0; 16],
                block_type: PLAIN.into_bytes(),
                parent: BlockParent::Block(listed.id).encode(),
                linked: false,
            }
        )],
        "a block that is somewhere already is placed too, which its host takes out of there"
    );
}
