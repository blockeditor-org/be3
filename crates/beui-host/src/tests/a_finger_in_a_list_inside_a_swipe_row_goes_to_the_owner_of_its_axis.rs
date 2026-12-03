use super::*;
use crate::FingerClaim;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Scroll;
use beui::{Direction, PointerPress};

#[test]
fn a_finger_in_a_list_inside_a_swipe_row_goes_to_the_owner_of_its_axis() {
    let _root = crate::reactive::RootScope::new();
    let swiped = create_signal(false);
    let scroll = NodeRef::new();
    let document = build_node(move || {
        let press = beui::styled::Press::new().on_press(move |_: PointerPress| swiped.set(false));
        let gesture = beui::styled::Drag::new()
            .on_drag(move |_: PointerPress| swiped.set(true))
            .press(press);
        view! {
            <Interactive
                presses={gesture.presses()}
                on_pointer={gesture.on_pointer()}
                takes={FingerClaim::along(Direction::Horizontal)}
            >
                <Frame width=240.0 height=200.0>
                    <Scroll @node_ref=&scroll style={plain_scroll()}>
                        <ForEach value={indices(20)}>|_: usize|
                            <Frame height=40.0 />
                        </ForEach>
                    </Scroll>
                </Frame>
            </Interactive>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    // Sideways first: a finger landing on a list still flinging stops it and is the list's.
    harness.touch(TouchPhase::Start, pos2(60.0, 100.0));
    harness.touch(TouchPhase::Move, pos2(180.0, 102.0));
    harness.touch(TouchPhase::End, pos2(180.0, 102.0));
    assert!(
        swiped.get_untracked(),
        "the row takes a finger moved sideways"
    );

    harness.touch(TouchPhase::Start, pos2(100.0, 150.0));
    harness.touch(TouchPhase::Move, pos2(102.0, 70.0));
    harness.touch(TouchPhase::End, pos2(102.0, 70.0));
    assert!(
        harness.document().scroll_offset(scroll) > 0.0,
        "the list takes a finger moved up"
    );
    assert!(!swiped.get_untracked(), "the row hears no drag");
}
