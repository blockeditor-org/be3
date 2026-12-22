use be_sdk_beui::beui::Pos2;

use super::*;

#[test]
fn a_block_dragged_over_the_map_shows_its_marker_and_becomes_a_point_there() {
    let mut editor = editor();
    serve_tiles(&mut editor);
    editor.settle();
    let (block, over) = (Uuid::from_u128(9), Pos2::new(300.0, 260.0));

    editor.host().set_editable(false);
    editor.run();
    editor.drag_block(over, block, Uuid::from_u128(10), true);
    editor.run();
    assert_eq!(
        editor.take_drops(),
        [None],
        "one that can only be read takes nothing"
    );
    editor.host().set_editable(true);
    editor.run();

    editor.drag_block(over, block, Uuid::from_u128(10), false);
    editor.run();
    assert!(editor.said().accepts_drag);
    assert!(editor.shown("map.arriving"));
    editor.snapshot("a_block_dragged_over_the_map_shows_the_marker_it_would_add");

    editor.drag_block(over, block, Uuid::from_u128(10), true);
    editor.settle();
    assert!(!editor.shown("map.arriving"));
    assert!(
        matches!(editor.take_drops()[..], [Some(_)]),
        "it says where it put it"
    );
    let map = map(&editor);
    let points: Vec<Uuid> = map
        .points()
        .into_iter()
        .map(|point| point.block_id)
        .collect();
    assert_eq!(points, [block]);
}
