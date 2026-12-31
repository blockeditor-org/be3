use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Input, Key, Modifiers, Pos2};
use be_type_example_counter::CounterContent;

/// And so does one given another place in the order. In no frame on the way is the picture missing,
/// nor is its block placed again, which would have its app say anew what it is.
#[test]
fn a_card_dropped_into_a_frame_or_out_of_it_keeps_its_picture() {
    let counter = Uuid::from_u128(100);
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut card = placed(1, CanvasShape::Block, CanvasPoint::new(160.0, 0.0));
    card.block = Some(counter);
    let above = slab(2, CanvasPoint::new(160.0, 120.0));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let canvas = vector([frame.clone(), card.clone(), above.clone()]);
    let mut editor = open(&canvas, false, &[info]);
    show_pictures(&mut editor);
    let child = editor.children()[0].child;
    let shows = |editor: &BeuiTest<CanvasRoot>, when: &str| {
        let [picture] = pictures(editor)[..] else {
            panic!("one picture is shown {when}");
        };
        let card = editor.rect_of(&format!("infinite-canvas.entity.{}", card.id));
        let off = (picture.center() - card.center()).length();
        assert!(off <= 1.0, "{picture:?} is not on {card:?} {when}");
        let placed: Vec<_> = editor
            .children()
            .iter()
            .map(|placed| placed.child)
            .collect();
        assert_eq!(placed, [child], "{when}");
    };
    shows(&editor, "at rest");
    let at = on_screen(&editor, &above);
    let button = |pos: Pos2, pressed: bool| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    };
    let carry = |editor: &mut BeuiTest<CanvasRoot>, from: Pos2, to: Pos2| {
        editor.step(vec![Input::PointerMoved(from)]);
        editor.step(vec![button(from, true)]);
        for step in 1..=8 {
            let on_the_way = from + (to - from) * (step as f32 / 8.0);
            editor.step(vec![Input::PointerMoved(on_the_way)]);
            shows(editor, &format!("step {step} of the drag"));
        }
        editor.step(vec![button(to, false)]);
        shows(editor, "let go");
        for _ in 0..3 {
            editor.step(Vec::new());
            shows(editor, "after it was let go");
        }
    };
    carry(&mut editor, at(160.0, 0.0), at(-60.0, 0.0));
    assert_eq!(holders(&editor, [card.id]), [Some(frame.id)]);
    carry(&mut editor, at(-160.0, -60.0), at(-140.0, -30.0));
    assert_ne!(entities(&editor)[0], frame, "the frame was dragged");
    carry(&mut editor, at(-40.0, 30.0), at(160.0, 100.0));
    assert_eq!(holders(&editor, [card.id]), [None]);

    let place = |editor: &BeuiTest<CanvasRoot>| {
        entities(editor)
            .iter()
            .position(|entity| entity.id == card.id)
    };
    let before = place(&editor);
    editor.key(Key::BracketLeft, Modifiers::CTRL);
    assert_ne!(place(&editor), before, "it is behind what it lay over");
    shows(&editor, "in another order");
}
