use std::time::Duration;

use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use beui::text::{CaretHandle, handle_center};
use beui::{Pos2, TouchPhase, Vec2, vec2};
use uuid::Uuid;

use super::text;
use crate::root::TextRoot;
use be_type_text::TextBlock;

const WORDS: &str = "hello brave world\nsecond line here\nthird line";

/// A phone showing `WORDS`, with a finger's place on its first word.
fn phone() -> (BeuiTest<TextRoot>, Pos2) {
    let mut editor = BeuiTest::<TextRoot>::editing(Uuid::new_v4())
        .with_size(Vec2::new(390.0, 760.0))
        .on_phone();
    editor.hold(None, TextBlock::of(WORDS));
    editor.run();
    editor.tap(editor.rect_of("text.surface").center());
    editor.key(beui::Key::Home, beui::Modifiers::CTRL);
    let word = caret(&editor).center() + vec2(14.0, 0.0);
    editor.pause(Duration::from_secs(1));
    (editor, word)
}

/// The caret, or the end of the selection that moves.
fn caret(editor: &BeuiTest<TextRoot>) -> beui::Rect {
    let ime = editor.window().ime.as_ref();
    ime.expect("the text has the keyboard").cursor
}

/// Two taps, the second a little beside the first, slipping as it lifts.
fn double_tap(editor: &mut BeuiTest<TextRoot>, at: Pos2) {
    editor.tap(at);
    editor.pause(Duration::from_millis(200));
    let again = at + vec2(9.0, 5.0);
    editor.fingers(TouchPhase::Start, &[(1, again)]);
    editor.fingers(TouchPhase::Move, &[(1, again + vec2(3.0, 12.0))]);
    editor.fingers(TouchPhase::End, &[(1, again + vec2(3.0, 12.0))]);
    editor.pause(Duration::from_secs(1));
}

/// Drags the handle of the selection's end by `by`, from beside it, after holding it a while.
fn drag_end(editor: &mut BeuiTest<TextRoot>, by: Vec2) {
    let grip = handle_center(caret(editor), CaretHandle::End, 1.0) + vec2(12.0, 6.0);
    let grip = Pos2::new(grip.x, grip.y);
    editor.fingers(TouchPhase::Start, &[(1, grip)]);
    editor.pause(Duration::from_millis(700));
    for step in 1..=4 {
        editor.fingers(TouchPhase::Move, &[(1, grip + by * (step as f32 / 4.0))]);
    }
    editor.fingers(TouchPhase::End, &[(1, grip + by)]);
    editor.pause(Duration::from_secs(1));
}

#[test]
fn a_finger_selects_a_word_drags_its_handles_and_lets_go_of_it() {
    let (mut editor, word) = phone();
    double_tap(&mut editor, word);
    editor.type_text("X");
    assert_eq!(text(&editor), WORDS.replace("hello", "X"));

    let (mut editor, word) = phone();
    double_tap(&mut editor, word);
    editor.tap(word);
    editor.type_text("X");
    assert_eq!(
        text(&editor).replacen('X', "", 1),
        WORDS,
        "a tap in the selection drops it and puts the caret there"
    );

    let (mut editor, word) = phone();
    double_tap(&mut editor, word);
    drag_end(&mut editor, vec2(-60.0, 0.0));
    editor.type_text("X");
    assert_eq!(
        text(&editor),
        WORDS.replace("hello", "Xello"),
        "a handle stops a letter from the other"
    );

    let (mut editor, word) = phone();
    double_tap(&mut editor, word + vec2(40.0, 0.0));
    let row = caret(&editor).height();
    drag_end(&mut editor, vec2(-20.0, row * 2.0));
    editor.snapshot("handles_lie_over_a_selection_of_several_lines");
    let tap = caret(&editor).center() + vec2(-30.0, 0.0);
    editor.tap(tap);
    editor.type_text("X");
    assert_eq!(text(&editor).replacen('X', "", 1), WORDS);
}
