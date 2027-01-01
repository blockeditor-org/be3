use be_sdk_beui::{BlockCommand, BlockParent};

use super::*;

#[test]
fn paste_on_a_folder_moves_a_cut_link_out_of_where_it_was() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let listed = folder_of(&mut fixture, 4, "Folder", Vec::new());
    let elsewhere = Uuid::from_u128(9);
    let link = named_block(5, PLAIN, elsewhere, "Linked notes");
    let folder = listed.id;
    my_files(&mut fixture, vec![listed, link.clone()]);
    fixture.settle();

    fixture.choose_more(link.id, "Cut");
    fixture.test.take_requests();
    fixture.asked();
    paste_into_folder(&mut fixture, folder, link.id, Some(MY_FILES), false);
    assert_eq!(
        fixture.asked(),
        vec![(
            link.id,
            BlockCommand::Move {
                change: Uuid::nil(),
                block_type: PLAIN,
                source: BlockParent::Block(MY_FILES),
                destination: folder,
                is_reference: true,
            }
        )],
        "the link leaves the block the host says it was cut from for the folder"
    );

    paste_into_folder(&mut fixture, folder, link.id, Some(folder), false);
    assert_eq!(
        fixture.asked(),
        Vec::new(),
        "a link cut from the folder it is pasted on stays where it is"
    );

    fixture.choose_more(link.id, "Cut");
    fixture.test.take_requests();
    fixture.asked();
    paste_into_folder(&mut fixture, folder, link.id, None, false);
    assert_eq!(
        fixture.asked(),
        vec![(
            link.id,
            BlockCommand::Place {
                change: Uuid::nil(),
                block_type: PLAIN,
                parent: BlockParent::Block(folder),
                linked: true,
            }
        )],
        "once a paste elsewhere used the cut up, the host names no source and the pane links"
    );
}
