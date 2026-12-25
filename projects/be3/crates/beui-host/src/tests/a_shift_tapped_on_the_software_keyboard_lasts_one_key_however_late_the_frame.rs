use super::*;
use crate::keyboard::styled::key_center;
use crate::keyboard::unstyled::{Layer, Modifier, Value};
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_shift_tapped_on_the_software_keyboard_lasts_one_key_however_late_the_frame() {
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
    let center = |value| key_center(keyboard, Layer::Text, value).expect("it has the key");
    let (shift, w) = (
        center(Value::Modifier(Modifier::Shift)),
        center(Value::Char('w')),
    );

    let touch = |phase| touch_event(1, phase, shift);
    harness.frame(vec![touch(TouchPhase::Start)]);
    let up = (Duration::from_millis(50), touch(TouchPhase::End));
    let other = (
        Duration::from_millis(600),
        Input::PointerMoved(pos2(5.0, 5.0)),
    );
    harness.late_frame(Duration::from_secs(1), [up, other]);
    for _ in 0..2 {
        harness.touch(TouchPhase::Start, w);
        harness.touch(TouchPhase::End, w);
    }
    harness.frame(Vec::new());
    assert_eq!(typed.get_untracked(), "Ww");
}
