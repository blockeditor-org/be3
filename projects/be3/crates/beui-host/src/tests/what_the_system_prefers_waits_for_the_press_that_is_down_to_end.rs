use super::*;
use crate::{MainPointer, PreferenceLayer};

/// Nothing is laid out anew under a finger: a mouse unplugged, or the theme changed, while one is
/// down holds from the frame after it lifts.
#[test]
fn what_the_system_prefers_waits_for_the_press_that_is_down_to_end() {
    let mut intaken = Intaken::new();
    let touch = |phase| {
        beui_runner::Incoming::from(Input::Touch {
            id: TouchId {
                device: 0,
                finger: 1,
            },
            phase,
            pos: pos2(20.0, 20.0),
            force: None,
        })
    };
    let pointer = |intaken: &Intaken| intaken.runner.context().preferences().current().pointer;
    intaken.frame(1.0, [touch(TouchPhase::Start)]);
    intaken.runner.windows()[0]
        .reports
        .system_preferences(PreferenceLayer {
            pointer: Some(MainPointer::Coarse),
            ..PreferenceLayer::EMPTY
        });
    intaken.frame(1.0, [touch(TouchPhase::Move)]);
    assert_eq!(pointer(&intaken), MainPointer::Fine, "while it is down");
    intaken.frame(1.0, [touch(TouchPhase::End)]);
    assert_eq!(pointer(&intaken), MainPointer::Coarse, "once it lifted");
}
