use super::*;
use crate::input::LONG_PRESS_DELAY;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::PointerPress;

/// A frame later than the long-press delay may bring the finger's release with it: what counts is
/// how long the finger was down.
#[test]
fn a_tap_a_late_frame_brings_whole_is_a_tap_and_a_finger_still_down_then_is_held() {
    let _root = crate::reactive::RootScope::new();
    let heard = create_signal::<Vec<&str>>(Vec::new());
    let hears = move |what| heard.update(|heard| heard.push(what));
    let document = build_node(move || {
        let press = beui::styled::Press::new()
            .on_click(move || hears("tap"))
            .on_secondary_press(move |_: PointerPress| {
                hears("menu");
                true
            });
        view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Frame width=300.0 height=300.0 />
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let at = pos2(50.0, 50.0);
    let millis = Duration::from_millis;
    let late = LONG_PRESS_DELAY + millis(200);
    let down = || touch_event(1, TouchPhase::Start, at);
    let up = || touch_event(1, TouchPhase::End, at);
    let mut heard_of = |frames: Vec<(Duration, Vec<(Duration, Input)>)>| {
        for (late, inputs) in frames {
            harness.late_frame(late, inputs);
        }
        let of = heard.get_untracked();
        heard.set(Vec::new());
        harness.pause(millis(1_000));
        of
    };

    let soon = millis(0);
    let release = vec![(millis(8), up())];
    assert_eq!(
        heard_of(vec![(soon, vec![(soon, down())]), (late, release)]),
        ["tap"],
        "the frame after the press is late and brings the release"
    );
    let both = vec![(soon, down()), (millis(8), up())];
    assert_eq!(
        heard_of(vec![(late, both)]),
        ["tap"],
        "one late frame brings both"
    );
    let held = vec![(soon, down()), (LONG_PRESS_DELAY + millis(100), up())];
    assert_eq!(
        heard_of(vec![(late, held)]),
        ["menu"],
        "a finger that was down for long is held, though its release comes with the press"
    );
    assert_eq!(
        heard_of(vec![(late, vec![(soon, down())])]),
        ["menu"],
        "a finger still down as the late frame is drawn is held"
    );
}
