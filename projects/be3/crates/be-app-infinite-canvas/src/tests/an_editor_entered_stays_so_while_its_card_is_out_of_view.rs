use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Pos2, Rect};
use be_sdk_beui::{ChildMode, InteractionMode};
use be_type_example_counter::CounterContent;

#[test]
fn an_editor_entered_stays_so_while_its_card_is_out_of_view() {
    let counter = Uuid::new_v4();
    let mut card = entity(Uuid::from_u128(1));
    card.shape = CanvasShape::Editor;
    card.block = Some(counter);
    card.transform =
        CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(240.0, 180.0), 0.0);
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor = open(&Canvas::with_entities([card]), false, &[info]);
    let modes = |editor: &mut BeuiTest<CanvasRoot>| {
        for _ in 0..2 {
            editor.report_children(|_, status| {
                status.interaction = InteractionMode::Live;
                status.capabilities.pan_and_zoom = true;
            });
            editor.run();
        }
        let children = editor.children();
        children.iter().map(|child| child.mode).collect::<Vec<_>>()
    };
    modes(&mut editor);
    editor.click(editor.children()[0].rect.center());
    let entered = modes(&mut editor);
    assert!(matches!(entered[..], [ChildMode::Active(_)]));

    let size = Vec2::new(800.0, 600.0);
    let far = Pos2::new(50_000.0, 50_000.0);
    editor.set_view(Rect::from_center_size(far, size), 1.0);
    modes(&mut editor);
    editor.set_view(Rect::from_center_size(Pos2::ZERO, size), 1.0);
    assert_eq!(modes(&mut editor), entered);
}
