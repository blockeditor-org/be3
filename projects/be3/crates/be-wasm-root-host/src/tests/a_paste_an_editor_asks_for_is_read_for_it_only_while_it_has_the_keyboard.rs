use be_lib_geometry::pos2;
use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{ClipItem, Key, Modifiers, clipboard::formats};
use be_sdk_root_testing::{ORIGIN, SCREEN_SIZE};

use super::*;

/// Has the triangle, which has the keyboard, ask for a paste with P: the root reads the
/// clipboard for it, in the formats its window takes. Answers the read's id.
pub(super) fn ask_with_p(root: &mut Root, time: &mut u64) -> u64 {
    let read = (0..8)
        .find_map(|step_at| {
            if step_at == 0 {
                root.input(
                    None,
                    1.0,
                    be_lib_ui_types::input::encode(&chord(Key::P, Modifiers::NONE)),
                )
                .expect("the root takes input");
            }
            *time += 1;
            step(root, *time);
            let pastes = root.take_pastes();
            (!pastes.is_empty()).then_some(pastes)
        })
        .expect("the paste the triangle asked for with the keyboard is read for it");
    let [(id, read_as)] = &read[..] else {
        panic!("one paste is read: {read:?}");
    };
    assert_eq!(read_as, &[formats::TEXT.to_owned()]);
    *id
}

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    ..Modifiers::NONE
};

#[test]
fn a_paste_an_editor_asks_for_is_read_for_it_only_while_it_has_the_keyboard() {
    let mut root = embedding();
    let mut time = 1;
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "the triangle shows",
        |done| shown(done).len() >= 3,
    );
    // A press gives the triangle's screen the keyboard.
    let on_triangle = pos2(ORIGIN.0 + 10.0, ORIGIN.1 + SCREEN_SIZE.1 as f32 / 2.0);
    root.input(
        None,
        1.0,
        be_lib_ui_types::input::encode(&click(on_triangle)),
    )
    .expect("the root takes input");
    for _ in 0..4 {
        time += 1;
        step(&mut root, time);
    }
    assert!(root.take_pastes().is_empty(), "nothing asked to paste yet");

    // The keyboard moves to the root's dialog before the read lands: what it brings reaches
    // no view, not the dialog's field (be-host-tests show it reaches no editor either, through
    // the stack's instance, which serves an editor's copies: this root spawns the triangle
    // itself). The triangle, which asks again once it lost the keyboard, has nothing read for it.
    let id = ask_with_p(&mut root, &mut time);
    open_dialog(&mut root, &mut time);
    root.answer_paste(id, Some(be_wasm_ops::encode(&ClipItem::text("secret"))));
    for _ in 0..8 {
        time += 1;
        step(&mut root, time);
    }
    assert!(
        root.take_pastes().is_empty(),
        "an editor without the keyboard has nothing read for it"
    );
    let typed: Vec<_> = [ImeEvent::Enabled, ImeEvent::CommitText("ok".to_owned())]
        .into_iter()
        .map(|event| Input::Ime(event).into())
        .collect();
    root.input(None, 1.0, be_lib_ui_types::input::encode(&typed))
        .expect("the root takes input");
    let mut copy = chord(Key::A, CTRL);
    copy.extend(chord(Key::C, CTRL));
    let copied = (0..8)
        .find_map(|step_at| {
            if step_at == 2 {
                root.input(None, 1.0, be_lib_ui_types::input::encode(&copy))
                    .expect("the root takes input");
            }
            time += 1;
            step(&mut root, time);
            root.take_copies().pop()
        })
        .expect("Ctrl+C in the field copies to the host's clipboard");
    let text = copied
        .iter()
        .filter_map(|item| be_wasm_ops::decode::<ClipItem>(item))
        .find_map(|item| item.as_text())
        .expect("the copy holds plain text");
    assert_eq!(
        text, "ok",
        "the field holds only what was typed: the paste read for the triangle landed after the \
         keyboard left it, and reached nothing"
    );
}
