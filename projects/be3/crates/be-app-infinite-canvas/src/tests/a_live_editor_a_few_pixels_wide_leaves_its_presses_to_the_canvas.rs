use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers, Rect, pos2};
use be_sdk_beui::{ChildMode, InteractionMode, ResizeMode};
use be_type_example_counter::CounterContent;

/// Zoomed far out, a press is to select it.
#[test]
fn a_live_editor_a_few_pixels_wide_leaves_its_presses_to_the_canvas() {
    let counter = Uuid::new_v4();
    let mut placed = entity(Uuid::from_u128(1));
    placed.shape = CanvasShape::Editor;
    placed.block = Some(counter);
    placed.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(240.0, 180.0),
        0.0,
    ));
    let known = [BlockInfo::new(
        counter,
        CounterContent::CONTENT_TYPE,
        BlockParent::Root,
    )];
    let mut editor = open(&vector([placed]), false, &known);
    let size = editor.rect().size();
    let center = pos2(size.x / 2.0, size.y / 2.0);
    for pan_and_zoom in [false, true] {
        let mut zoom = |scale: f32| {
            editor.set_view(Rect::from_center_size(center, size * scale), scale);
            for _ in 0..2 {
                editor.report_children(|_, status| {
                    status.interaction = InteractionMode::Live;
                    status.capabilities.pan_and_zoom = pan_and_zoom;
                    status.resize = ResizeMode::Both;
                });
                editor.run();
            }
            editor.children()[0].mode
        };
        zoom(1.0);
        assert_eq!(zoom(0.05), ChildMode::Passive, "it stays, for a look");
        let rect = editor.children()[0].rect;
        editor.click(rect.center());
        editor.run();
        assert_eq!(
            editor.children()[0].mode,
            ChildMode::Passive,
            "a click does not hand it the frame"
        );
        assert!(
            editor.shown("infinite-canvas.selection"),
            "a click selects it"
        );
        editor.key(Key::Escape, Modifiers::NONE);
        editor.run();
    }
}
