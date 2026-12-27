use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// What scrolls hears every press on it, for a drag that starts there, and is still no nearer to a
/// finger than a control a little beside it.
#[test]
fn a_touch_beside_a_control_in_what_scrolls_reaches_it() {
    let _root = crate::reactive::RootScope::new();
    let presses = create_signal(0);
    let document = build_node(move || {
        let press =
            beui::styled::Press::new().on_click(move || presses.update(|presses| *presses += 1));
        view! {
            <beui::styled::Scroll>
                <List spacing=0.0>
                    <Frame padding=40.0>
                        <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                            <Frame width=30.0 height=30.0 />
                        </Interactive>
                    </Frame>
                    <Frame height=2000.0 />
                </List>
            </beui::styled::Scroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let mut tap = |x: f32| {
        harness.touch(TouchPhase::Start, pos2(x, 55.0));
        harness.touch(TouchPhase::End, pos2(x, 55.0));
        harness.settle();
        presses.get_untracked()
    };
    assert_eq!(tap(30.0), 1, "10 points beside it");
    assert_eq!(tap(20.0), 1, "out of reach");
}
