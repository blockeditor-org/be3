use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::PointerPress;

#[test]
fn presses_are_double_clicks_by_when_they_happened_not_by_when_their_frames_came() {
    let _root = crate::reactive::RootScope::new();
    let clicks = create_signal::<Vec<u32>>(Vec::new());
    let document = build_node(move || {
        let press = beui::styled::Press::new().on_press(move |press: PointerPress| {
            clicks.update(|clicks| clicks.push(press.clicks));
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
    let tap = |after: u64| {
        [
            (millis(after), touch_event(1, TouchPhase::Start, at)),
            (millis(after + 8), touch_event(1, TouchPhase::End, at)),
        ]
    };

    // The second happens 100 ms after the first, in a frame 500 ms after the first's.
    harness.late_frame(millis(0), tap(0));
    harness.late_frame(millis(500), tap(100));
    assert_eq!(clicks.get_untracked(), [1, 2]);

    clicks.set(Vec::new());
    harness.pause(millis(1_000));
    harness.late_frame(millis(1_000), [tap(0), tap(600)].concat());
    assert_eq!(
        clicks.get_untracked(),
        [1, 1],
        "two slow taps one frame brings are no double-click"
    );
}
