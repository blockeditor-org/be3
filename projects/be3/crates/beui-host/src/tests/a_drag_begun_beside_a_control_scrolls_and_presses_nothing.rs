use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::TOUCH_DRAG_THRESHOLD;

/// A finger down a little beside a control is on that control, and is the scroll's once it moves.
#[test]
fn a_drag_begun_beside_a_control_scrolls_and_presses_nothing() {
    let _root = crate::reactive::RootScope::new();
    let presses = create_signal(0);
    let scroll = NodeRef::new();
    let document = build_node(move || {
        let press =
            beui::styled::Press::new().on_click(move || presses.update(|presses| *presses += 1));
        view! {
            <PlainScroll @node_ref=&scroll>
                <Frame padding=40.0>
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame width=30.0 height=30.0 />
                    </Interactive>
                </Frame>
                <Frame height=2000.0 />
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let moved = TOUCH_DRAG_THRESHOLD + 10.0;
    harness.touch(TouchPhase::Start, pos2(30.0, 55.0));
    harness.touch(TouchPhase::Move, pos2(30.0, 55.0 - moved));
    assert!((harness.document().scroll_offset(scroll.get()) - 10.0).abs() < 0.01);
    harness.touch(TouchPhase::Move, pos2(30.0, 55.0));
    harness.touch(TouchPhase::End, pos2(30.0, 55.0));
    harness.settle();
    assert_eq!(presses.get_untracked(), 0);
}
