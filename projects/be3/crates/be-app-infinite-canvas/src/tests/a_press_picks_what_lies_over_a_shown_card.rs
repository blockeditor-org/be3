use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_example_counter::CounterContent;

/// An arrow over it, a frame's name over it, and a frame over it, which covers it.
#[test]
fn a_press_picks_what_lies_over_a_shown_card() {
    let counter = Uuid::from_u128(100);
    let at = |x: f32, y: f32| CanvasPoint::new(x, y);
    let mut card = placed(1, CanvasShape::Block, at(0.0, 0.0));
    card.set_size(at(400.0, 240.0));
    card.block = Some(counter);
    let arrow = path(Uuid::from_u128(2), &[at(-180.0, -80.0), at(180.0, -80.0)]);
    let over = frame(3, at(0.0, 60.0), at(200.0, 100.0));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&vector([card.clone(), arrow, over]), false, &[info]);
    show_pictures(&mut editor);
    assert_eq!(pictures(&editor).len(), 1);
    let on = on_screen(&editor, &card);
    let mut picks = |x: f32, y: f32, expected: &str| {
        editor.click(on(x, y));
        editor.settle();
        let picked = editor.label("infinite-canvas.selection");
        assert_eq!(picked, expected, "at {x}, {y}");
    };
    picks(-150.0, 0.0, "Block selected");
    picks(0.0, -80.0, "Line selected");
    picks(-150.0, 0.0, "Block selected");
    picks(-90.0, 4.0, "Frame selected");
    picks(-150.0, 0.0, "Block selected");
    picks(98.0, 60.0, "Frame selected");
    picks(0.0, -80.0, "Line selected");
    picks(0.0, 60.0, "Canvas");
}
