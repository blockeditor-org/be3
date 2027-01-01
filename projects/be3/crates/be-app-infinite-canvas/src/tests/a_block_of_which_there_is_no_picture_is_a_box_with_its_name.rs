use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// One turned, one that this canvas has no block of, and beside them one whose block is shown, on
/// a page of its own that no dot of the canvas shows through.
#[test]
fn a_block_of_which_there_is_no_picture_is_a_box_with_its_name() {
    let counter = Uuid::from_u128(100);
    let card = |id: u128, x: f32, block: Option<Uuid>| {
        let mut card = placed(id, CanvasShape::Block, CanvasPoint::new(x, 0.0));
        card.set_size(CanvasPoint::new(200.0, 150.0));
        card.block = block;
        card
    };
    let mut turned = card(1, -220.0, Some(counter));
    turned.turn_to(0.3);
    let canvas = Canvas::with_entities([turned, card(2, 20.0, None)]);
    let mut info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    info.set_name("How often it rained");
    let mut editor = open(&canvas, false, &[info]);
    editor.run();
    editor.snapshot("a_block_of_which_there_is_no_picture_is_a_box_with_its_name");
    assert_eq!(
        editor.accessible_label("infinite-canvas.entity.00000000-0000-0000-0000-000000000001"),
        Some("How often it rained".to_owned())
    );
    editor.available_children();
    editor.run();
    editor.snapshot("a_block_of_which_there_is_no_picture_is_a_box_with_its_name.pictured");
}
