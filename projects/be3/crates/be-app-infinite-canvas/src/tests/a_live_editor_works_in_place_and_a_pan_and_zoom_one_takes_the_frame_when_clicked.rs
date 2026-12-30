use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers, TouchPhase};
use be_sdk_beui::{ChildMode, InteractionMode, ResizeMode};
use be_type_example_counter::CounterContent;

#[test]
fn a_live_editor_works_in_place_and_a_pan_and_zoom_one_takes_the_frame_when_clicked() {
    let counter = Uuid::new_v4();
    let mut placed = entity(Uuid::from_u128(1));
    placed.shape = CanvasShape::Editor;
    placed.block = Some(counter);
    placed.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(240.0, 180.0),
        0.0,
    ));
    let mut editor = open(
        &Canvas::with_entities([placed]),
        false,
        &[BlockInfo::new(
            counter,
            CounterContent::CONTENT_TYPE,
            BlockParent::Root,
        )],
    );
    let live = |editor: &mut BeuiTest<CanvasRoot>, pan_and_zoom: bool| {
        editor.report_children(|_, status| {
            status.interaction = InteractionMode::Live;
            status.capabilities.pan_and_zoom = pan_and_zoom;
            status.resize = ResizeMode::Both;
        });
        editor.run();
    };
    live(&mut editor, false);
    live(&mut editor, false);
    let entered = |serial: u64| ChildMode::Active(serial.try_into().expect("from 1"));
    let mode = |editor: &BeuiTest<CanvasRoot>| {
        let children = editor.children();
        assert_eq!(children.len(), 1, "the canvas places its one editor");
        children[0].mode
    };
    assert_eq!(
        mode(&editor),
        ChildMode::InPlace,
        "an editor without a camera of its own takes input where it is"
    );

    live(&mut editor, true);
    live(&mut editor, true);
    assert_eq!(mode(&editor), ChildMode::Passive);
    let at = editor.children()[0].rect.center();
    editor.click(at);
    live(&mut editor, true);

    assert_eq!(
        mode(&editor),
        entered(1),
        "clicking an editor with a camera hands it the frame"
    );

    editor.key(Key::Escape, Modifiers::NONE);
    live(&mut editor, true);
    assert_eq!(mode(&editor), ChildMode::Passive);
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    editor.fingers(TouchPhase::Cancel, &[(1, at)]);
    live(&mut editor, true);
    assert_eq!(
        mode(&editor),
        entered(2),
        "the press goes on in the editor it gave the frame to, which takes nothing back"
    );

    // The host takes it back, though it never said that it is active.
    editor.report_children(|_, status| {
        status.interaction = InteractionMode::Live;
        status.capabilities.pan_and_zoom = true;
        status.taken_back = 2u64.try_into().ok();
    });
    editor.run();
    assert_eq!(mode(&editor), ChildMode::Passive);
}
