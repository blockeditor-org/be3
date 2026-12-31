use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// The page is painted with the picture, in the one group that fades.
#[test]
fn a_picture_of_a_block_and_its_page_fade_as_one() {
    let counter = Uuid::from_u128(100);
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::default());
    card.set_size(CanvasPoint::new(200.0, 150.0));
    card.block = Some(counter);
    card.style.opacity = 0.5;
    card.turn_to(0.3);
    let mut behind = placed(2, CanvasShape::Rectangle, CanvasPoint::default());
    behind.set_size(CanvasPoint::new(300.0, 60.0));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&Canvas::with_entities([behind, card]), false, &[info]);
    editor.available_children();
    editor.run();
    assert_eq!(editor.children()[0].opacity, 1.0, "it is not faded twice");
    editor.snapshot("a_picture_of_a_block_and_its_page_fade_as_one");
}
