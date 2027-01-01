use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::{FingerClaim, HostPlacement, WindowId, WindowPlacement};

/// Onto a window whose place nothing told, from a row that a finger lifts once held: a finger that
/// was not held may as well be scrolling, and is nobody's.
#[test]
fn a_finger_that_strays_lifts_only_what_it_is_already_held_by() {
    let _root = RootScope::new();
    let (home, other) = (WindowId::next(), WindowId::next());
    let drags = create_signal(0);
    let cancels = create_signal(0);
    let document = build_node(move || {
        let placed = |name: &str| WindowPlacement::Host(HostPlacement(name.to_owned()));
        let row = beui::styled::Drag::new()
            .on_drag(move |_: PointerPress| drags.update(|drags| *drags += 1))
            .press(
                beui::styled::Press::new()
                    .on_cancel(move || cancels.update(|cancels| *cancels += 1)),
            );
        view! {
            <Layers>
                <Window
                    id={Some(home)}
                    size={vec2(200.0, 200.0)}
                    placement={placed("home")}
                >|_handle: WindowHandle|
                    <Interactive
                        presses={row.presses()}
                        on_pointer={row.on_pointer()}
                        takes={FingerClaim::after_hold()}
                    >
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
    touch(&mut harness, other, TouchPhase::Move);
    assert_eq!(
        (drags.get_untracked(), cancels.get_untracked()),
        (0, 1),
        "the row loses a finger it did not hold"
    );
    touch(&mut harness, other, TouchPhase::End);
    assert_eq!((drags.get_untracked(), cancels.get_untracked()), (0, 1));

    touch(&mut harness, home, TouchPhase::Start);
    harness.advance(crate::input::LONG_PRESS_DELAY);
    harness.frame(Vec::new());
    touch(&mut harness, other, TouchPhase::Move);
    assert!(drags.get_untracked() > 0, "one it holds lifts it");
    touch(&mut harness, other, TouchPhase::End);

    drags.set(0);
    press_in(&mut harness, home, at, true);
    harness.frame_in(other, vec![Input::PointerMoved(at)]);
    assert!(drags.get_untracked() > 0, "and so does the mouse");
    press_in(&mut harness, other, at, false);
}
