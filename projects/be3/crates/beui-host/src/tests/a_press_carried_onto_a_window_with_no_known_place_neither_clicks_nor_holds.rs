use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::{HostPlacement, WindowId, WindowPlacement};

/// Two windows whose places nothing told: a finger that goes straight from one onto the other has
/// moved, however little can be said of how far.
#[test]
fn a_press_carried_onto_a_window_with_no_known_place_neither_clicks_nor_holds() {
    let _root = RootScope::new();
    let (home, other) = (WindowId::next(), WindowId::next());
    let clicks = create_signal(0);
    let held = create_signal(0);
    let document = build_node(move || {
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        let press = beui::styled::Press::new()
            .on_click(move || clicks.update(|clicks| *clicks += 1))
            .on_secondary_press(move |_: PointerPress| {
                held.update(|held| *held += 1);
                true
            });
        view! {
            <Layers>
                <Window
                    id={Some(home)}
                    size={vec2(200.0, 200.0)}
                    placement={placed("home")}
                >|_handle: WindowHandle|
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame />
                    </Interactive>
                </Window>
                <Window
                    id={Some(other)}
                    size={vec2(200.0, 200.0)}
                    placement={placed("other")}
                >|_handle: WindowHandle|
                    <Frame />
                </Window>
            </Layers>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let at = pos2(100.0, 100.0);
    let touch = |harness: &mut Harness, window, phase| {
        harness.frame_in(window, vec![touch_event(1, phase, at)]);
    };

    touch(&mut harness, home, TouchPhase::Start);
    touch(&mut harness, home, TouchPhase::End);
    assert_eq!(clicks.get_untracked(), 1, "a tap clicks");

    touch(&mut harness, home, TouchPhase::Start);
    touch(&mut harness, other, TouchPhase::Move);
    touch(&mut harness, other, TouchPhase::End);
    assert_eq!(clicks.get_untracked(), 1, "let go of elsewhere it does not");

    touch(&mut harness, home, TouchPhase::Start);
    touch(&mut harness, other, TouchPhase::Move);
    harness.advance(crate::input::LONG_PRESS_DELAY);
    harness.frame(Vec::new());
    assert_eq!(held.get_untracked(), 0, "nor is it held where it began");
    touch(&mut harness, other, TouchPhase::End);
    assert_eq!(clicks.get_untracked(), 1);

    touch(&mut harness, home, TouchPhase::Start);
    harness.advance(crate::input::LONG_PRESS_DELAY);
    harness.frame(Vec::new());
    assert_eq!(held.get_untracked(), 1, "one that stays is");
    touch(&mut harness, home, TouchPhase::End);
}
