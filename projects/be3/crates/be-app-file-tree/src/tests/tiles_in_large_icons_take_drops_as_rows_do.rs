use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockCommand, BlockParent, BlockQuery};
use be_type_workspace::FolderContent;

use super::*;

/// A point `fraction` of the way across `tile`, at its middle height.
fn along(tile: be_sdk_beui::beui::Rect, fraction: f32) -> Pos2 {
    Pos2::new(tile.left() + tile.width() * fraction, tile.center().y)
}

/// Shown as large icons, a folder's tiles take drops as its rows do: a tile carried onto a
/// folder's tile moves into it, carried beside a sibling it is reordered there (not while the
/// folder is sorted), and a block carried in from elsewhere drops onto a folder's tile.
#[test]
fn tiles_in_large_icons_take_drops_as_rows_do() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let outer = Uuid::from_u128(4);
    let note = named_block(5, PLAIN, outer, "Note");
    let inbox = named_block(6, FolderContent::CONTENT_TYPE, outer, "Inbox");
    let plans = named_block(7, PLAIN, outer, "Plans");
    let todo = named_block(8, PLAIN, outer, "Todo");
    let inside = vec![note.clone(), inbox.clone(), plans.clone(), todo.clone()];
    let listed = folder_of(&mut fixture, 4, "Outer", inside.clone());
    my_files(&mut fixture, vec![listed]);
    fixture.settle();
    fixture.test.click(format!("file-tree.{outer}.row"));
    fixture
        .host
        .set_blocks(BlockQuery::References(outer), inside.clone());
    fixture.settle();
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Large icons");
    fixture.settle();
    fixture.test.take_block_commands();

    // Onto a folder's tile: moved into it.
    fixture.lift(todo.id);
    let into_inbox = fixture.row(inbox.id).center();
    assert_eq!(
        fixture.carry(todo.id, PLAIN, into_inbox),
        Some(true),
        "the middle of a folder's tile takes the tile into it"
    );
    fixture.test.snapshot("a_tile_carried_onto_a_folder_s_tile");
    fixture.put_down(todo.id, PLAIN, into_inbox);
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            todo.id,
            BlockCommand::Move {
                block_type: PLAIN.into_bytes(),
                source: BlockParent::Block(outer).encode(),
                destination: inbox.id.into_bytes(),
                is_reference: false,
            }
        )],
        "dropped on the folder's tile, Todo moves into it"
    );
    assert_eq!(
        fixture.carry(todo.id, PLAIN, fixture.row(note.id).center()),
        Some(false),
        "the middle of a tile that holds nothing takes no drop"
    );
    fixture.put_down(todo.id, PLAIN, fixture.row(note.id).center());
    fixture.test.take_block_commands();

    // Beside a sibling: reordered there, the tiles parting for it.
    let resting = fixture.row(plans.id);
    fixture.lift(todo.id);
    let before_plans = along(resting, 0.1);
    assert_eq!(
        fixture.carry(todo.id, PLAIN, before_plans),
        Some(true),
        "the left side of a tile takes the tile before it"
    );
    fixture.test.record();
    for _ in 0..6 {
        fixture.test.advance(std::time::Duration::from_millis(16));
        fixture.test.run();
        fixture.test.record();
    }
    fixture.test.settle();
    assert_ne!(
        fixture.row(plans.id),
        resting,
        "Plans moves along to open a gap after Inbox"
    );
    fixture
        .test
        .snapshot("a_tile_carried_among_its_siblings_parts_them");
    fixture.put_down(todo.id, PLAIN, before_plans);
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            todo.id,
            BlockCommand::Reorder {
                parent: outer.into_bytes(),
                after: Some(inbox.id.into_bytes()),
            }
        )],
        "the drop asks the folder to put Todo after Inbox, and nothing else"
    );
    fixture.host.set_blocks(
        BlockQuery::References(outer),
        vec![note.clone(), inbox.clone(), todo.clone(), plans.clone()],
    );
    fixture.test.settle();
    assert_eq!(
        fixture.row(todo.id),
        resting,
        "once listed in the new order, the gap closes with Todo in it"
    );

    // From elsewhere: only onto a folder's tile.
    let carried = Uuid::from_u128(9);
    assert_eq!(
        fixture.carry(carried, PLAIN, along(fixture.row(note.id), 0.1)),
        Some(false),
        "a block carried in from elsewhere is never put among the tiles"
    );
    let into_inbox = fixture.row(inbox.id).center();
    assert_eq!(
        fixture.carry(carried, PLAIN, into_inbox),
        Some(true),
        "a folder's tile takes it"
    );
    fixture.test.drag_block(into_inbox, carried, PLAIN, true);
    fixture.settle();
    assert_eq!(
        fixture.test.take_block_commands(),
        vec![(
            carried,
            BlockCommand::Place {
                block_type: PLAIN.into_bytes(),
                parent: inbox.id.into_bytes(),
                linked: false,
            }
        )],
        "dropped, it is placed in the folder"
    );

    // Sorted: nothing goes among the tiles.
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Name");
    fixture.settle();
    fixture.lift(plans.id);
    assert_eq!(
        fixture.carry(plans.id, PLAIN, along(fixture.row(note.id), 0.1)),
        Some(false),
        "a sorted folder takes no tile between its children"
    );
    fixture.put_down(plans.id, PLAIN, along(fixture.row(note.id), 0.1));
    assert_eq!(fixture.test.take_block_commands(), Vec::new());
}
