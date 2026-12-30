use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Input, Key, Modifiers};

#[test]
fn a_paste_goes_into_the_frame_selected_and_a_frames_copy_beside_it() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[frame.clone(), mark.clone()]);
    let at = on_screen(&editor, &mark);
    let edge = at(-160.0, 50.0);
    let copy = |editor: &mut BeuiTest<CanvasRoot>| {
        editor.key(Key::C, Modifiers::CTRL);
        let [items] = &editor.take_copied(formats::CANVAS_ITEMS)[..] else {
            panic!("it is copied once");
        };
        items.clone()
    };
    let paste = |editor: &mut BeuiTest<CanvasRoot>, items| {
        editor.step(vec![Input::Paste(items)]);
        editor.run();
    };

    editor.click(at(160.0, 0.0));
    let items = copy(&mut editor);
    editor.click(edge);
    editor.hover(at(160.0, 0.0));
    paste(&mut editor, items);
    let [_, pasted, _] = &entities(&editor)[..] else {
        panic!("one more");
    };
    assert_eq!(pasted.holder(), Some(frame.id));
    assert_eq!(
        (pasted.transform().center.x, pasted.transform().center.y),
        (-60.0, 0.0),
        "in its middle, as the pointer is beside it"
    );

    editor.click(edge);
    let items = copy(&mut editor);
    editor.hover(at(-60.0, 50.0));
    paste(&mut editor, items);
    let copied = entities(&editor);
    let frames: Vec<_> = copied.iter().filter(|held| held.is_frame()).collect();
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|frame| frame.holder().is_none()));
    assert_eq!(copied.len(), 5, "with what it holds");
}
