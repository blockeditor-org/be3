use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{ChildMode, Vec2};
use be_type_example_counter::CounterContent;

/// It is a picture of its block: a press selects it, a drag moves it, and a double-click or Enter
/// opens the block. The canvas shows it whole, laid out at the size it says it wants.
#[test]
fn a_card_is_selected_as_any_thing_and_opens_its_block() {
    let counter = Uuid::new_v4();
    let mut card = entity(Uuid::from_u128(1));
    card.shape = CanvasShape::Editor;
    card.block = Some(counter);
    card.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(240.0, 180.0),
        0.0,
    ));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&vector([card.clone()]), false, &[info]);
    let intrinsic = |editor: &BeuiTest<CanvasRoot>| editor.children()[0].intrinsic;
    let said = intrinsic(&editor).expect("it is laid out at some size");
    assert!(
        (said.x - 640.0).abs() < 0.01 && said.y < 480.0,
        "in the shape of its place: {said:?}"
    );
    editor.report_children(|_, status| status.state.intrinsic = Some(Vec2::new(800.0, 200.0)));
    editor.run();
    assert_eq!(intrinsic(&editor), Some(Vec2::new(800.0, 200.0)));
    let shown = editor.children()[0].rect;
    assert!(
        (shown.width() / shown.height() - 4.0).abs() < 0.01,
        "in its own proportions: {shown:?}"
    );
    assert_eq!(editor.children()[0].mode, ChildMode::Preview);

    let at = shown.center();
    editor.click(at);
    editor.run();
    assert!(editor.shown("infinite-canvas.selection"));
    assert_eq!(editor.children()[0].mode, ChildMode::Preview);
    assert!(editor.take_opens().is_empty(), "one press opens nothing");
    editor.key(Key::Enter, Modifiers::NONE);
    editor.run();
    let opened = |editor: &mut BeuiTest<CanvasRoot>| {
        let opens = editor.take_opens();
        opens.iter().map(|open| open.block_id).collect::<Vec<_>>()
    };
    assert_eq!(opened(&mut editor), [counter]);
    editor.double_click(at);
    editor.run();
    assert_eq!(opened(&mut editor), [counter]);
    assert_eq!(entities(&editor), [card.clone()]);

    editor.key(Key::Delete, Modifiers::NONE);
    editor.run();
    assert_eq!(entities(&editor), [], "its keys are the canvas's");
}
