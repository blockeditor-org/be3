use super::*;
use crate::keyboard::styled::key_center;
use crate::keyboard::unstyled::{Layer, Value};
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_key_swiped_on_the_software_keyboard_types_its_corner_however_late_the_frame() {
    let _root = crate::reactive::RootScope::new();
    let typed = create_signal(String::new());
    let document = build_node(move || {
        view! {
            <TextInput @test_id="field" value={typed} />
        }
    });
    let mut harness = Harness::new(document);
    harness.context().software_keyboard().enable();
    harness.frame(Vec::new());
    let field = harness.find("field");
    harness.click(harness.center(field));
    harness.context().software_keyboard().toggle();
    harness.frame(Vec::new());
    let keyboard = harness
        .context()
        .software_keyboard()
        .rect()
        .expect("the keyboard is open");
    let w = key_center(keyboard, Layer::Text, Value::Char('w')).expect("a w key");
    let off = pos2(w.x - 30.0, keyboard.top() - 40.0);
    let touch = |after, phase, pos| (Duration::from_millis(after), touch_event(1, phase, pos));
    let swiped = [
        touch(0, TouchPhase::Start, w),
        touch(800, TouchPhase::Move, off),
        touch(810, TouchPhase::End, off),
    ];
    harness.late_frame(Duration::from_secs(1), swiped);
    harness.frame(Vec::new());
    assert_eq!(typed.get_untracked(), "~");
}
