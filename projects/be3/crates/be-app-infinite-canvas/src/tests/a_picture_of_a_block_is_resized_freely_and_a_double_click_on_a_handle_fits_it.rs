use super::a_dropped_card_takes_its_childs_size_in_the_step_that_added_it::report;
use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Modifiers;
use be_sdk_beui::{Rect, Vec2};
use be_type_example_counter::CounterContent;

/// The picture lies whole in the box in the block's own proportions, turned as the box is. A corner keeps
/// the box's shape unless Shift is held, a side never does, and a double click on the handle of a side or corner gives it the
/// block's, with the other side where it was.
#[test]
fn a_picture_of_a_block_is_resized_freely_and_a_double_click_on_a_handle_fits_it() {
    let counter = Uuid::from_u128(100);
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::default());
    card.set_size(CanvasPoint::new(200.0, 100.0));
    card.block = Some(counter);
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&Canvas::with_entities([card]), false, &[info]);
    report(&mut editor, Some(Vec2::new(400.0, 200.0)));
    let shown = |editor: &BeuiTest<CanvasRoot>| editor.children()[0].rect;
    let size = |editor: &BeuiTest<CanvasRoot>| entities(editor)[0].transform().size;
    let first = shown(&editor);
    editor.click(first.center());
    editor.run();

    editor.drag(first.max, first.max + Vec2::new(100.0, 50.0));
    editor.run();
    assert_eq!(size(&editor), CanvasPoint::new(300.0, 150.0));
    let corner = shown(&editor).max;
    editor.hold_modifiers(Modifiers::SHIFT);
    editor.drag(corner, corner + Vec2::new(0.0, 150.0));
    editor.hold_modifiers(Modifiers::NONE);
    editor.run();
    assert_eq!(size(&editor), CanvasPoint::new(300.0, 300.0));
    let held = Rect::from_min_size(first.min, Vec2::splat(300.0));
    let picture = Rect::from_center_size(held.center(), Vec2::new(300.0, 150.0));
    assert_eq!(shown(&editor), picture, "whole, in its middle");

    editor.double_click(held.center() - Vec2::new(0.0, 150.0));
    editor.run();
    assert_eq!(size(&editor), CanvasPoint::new(300.0, 150.0));
    assert_eq!(shown(&editor).max, held.max, "its bottom stays");
    editor.double_click(held.center() + Vec2::new(150.0, 75.0));
    editor.run();
    assert_eq!(size(&editor), CanvasPoint::new(300.0, 150.0), "it fits");
    assert!(editor.take_opens().is_empty(), "nothing is opened by that");

    let side = held.center() + Vec2::new(150.0, 75.0);
    editor.drag(side, side - Vec2::new(50.0, 0.0));
    editor.run();
    assert_eq!(size(&editor), CanvasPoint::new(250.0, 150.0));

    let [mut turned] = <[_; 1]>::try_from(entities(&editor)).expect("there is one card");
    turned.turn_to(0.5);
    apply(
        &mut editor,
        InfiniteCanvasOperation::Update {
            entities: vec![turned],
        },
    );
    let [turned] = <[_; 1]>::try_from(entities(&editor)).expect("there is one card");
    assert_eq!(turned.transform().rotation, 0.5);
    assert_eq!(editor.children()[0].rotation, 0.5);
}
