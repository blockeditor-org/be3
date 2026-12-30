use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{ChildMode, InteractionMode};
use be_type_example_counter::CounterContent;

/// The host takes a while to hand the frame to an editor just entered. The outer canvas's tools
/// look as they did until it has, but its commands leave the card alone.
#[test]
fn the_outer_canvass_commands_do_nothing_from_when_an_editor_in_it_is_entered() {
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
    let mut editor = open(&Canvas::with_entities([card]), false, &[info]);
    for _ in 0..2 {
        editor.report_children(|_, status| {
            status.interaction = InteractionMode::Live;
            status.capabilities.pan_and_zoom = true;
        });
        editor.run();
    }
    let before = entities(&editor);
    editor.click(editor.children()[0].rect.center());
    editor.report_children(|_, status| {
        status.interaction = InteractionMode::Live;
        status.capabilities.pan_and_zoom = true;
        status.active = false;
    });
    editor.run();
    assert!(matches!(editor.children()[0].mode, ChildMode::Active(_)));
    for key in [Key::A, Key::D, Key::X] {
        editor.key(key, Modifiers::CTRL);
        editor.run();
        assert_eq!(entities(&editor), before, "after Ctrl+{key:?}");
    }
    editor.key(Key::Delete, Modifiers::NONE);
    editor.run();
    assert_eq!(entities(&editor), before, "after Delete");
}
