use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Input, Key, Modifiers};

#[test]
fn a_frame_pasted_again_lands_beside_its_copies_not_in_them() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut group = group();
    group.id = Uuid::from_u128(20);
    for holder in [frame, group] {
        let mut held = slab(1, CanvasPoint::new(-60.0, 0.0));
        held.name_holder(holder.id);
        let mark = slab(2, CanvasPoint::new(160.0, 0.0));
        let mut editor = vector_editor(&[holder.clone(), held, mark.clone()]);
        let at = on_screen(&editor, &mark);
        let edge = if holder.is_frame() { -160.0 } else { -60.0 };
        editor.click(at(edge, 0.0));
        editor.key(Key::C, Modifiers::CTRL);
        let [items] = &editor.take_copied(formats::CANVAS_ITEMS)[..] else {
            panic!("it is copied once");
        };
        editor.hover(at(-60.0, 60.0));
        for pasted in 1..=3 {
            editor.step(vec![Input::Paste(items.clone())]);
            editor.run();
            let all = entities(&editor);
            let copies: Vec<_> = (all.iter())
                .filter(|held| held.shape == holder.shape)
                .collect();
            assert_eq!(copies.len(), 1 + pasted);
            assert!(copies.iter().all(|copy| copy.holder().is_none()));
        }

        editor.click(at(160.0, 0.0));
        editor.key(Key::C, Modifiers::CTRL);
        let [items] = &editor.take_copied(formats::CANVAS_ITEMS)[..] else {
            panic!("the other is copied once");
        };
        if holder.is_frame() {
            editor.hover(at(-60.0, 60.0));
            editor.step(vec![Input::Paste(items.clone())]);
            editor.run();
            let all = entities(&editor);
            let within = all.iter().filter(|held| held.holder().is_some()).count();
            assert_eq!(within, 5, "another thing goes into a copy");
        }
    }
}
