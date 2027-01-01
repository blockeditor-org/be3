use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Input, Key, Modifiers};

#[test]
fn a_copy_of_a_copy_pasted_over_the_original_goes_beside_both() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut held = slab(1, CanvasPoint::new(-60.0, 0.0));
    held.name_holder(frame.id);
    let mark = slab(2, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[frame, held, mark.clone()]);
    let at = on_screen(&editor, &mark);
    editor.click(at(-160.0, 0.0));
    for copies in 1..=3 {
        // What was pasted last is what is selected.
        editor.key(Key::C, Modifiers::CTRL);
        let [items] = &editor.take_copied(formats::CANVAS_ITEMS)[..] else {
            panic!("it is copied once");
        };
        editor.hover(at(-60.0, 60.0));
        editor.step(vec![Input::Paste(items.clone())]);
        editor.run();
        let all = entities(&editor);
        let frames: Vec<_> = all.iter().filter(|held| held.is_frame()).collect();
        assert_eq!(frames.len(), 1 + copies);
        assert!(frames.iter().all(|frame| frame.holder().is_none()));
    }
}
