use super::*;
use crate::reactive::*;
use crate::unstyled::Camera;

#[test]
fn fingers_that_tap_beside_a_pan_zoom_leave_it_where_it_was_moved_to() {
    let document = build_node(move || {
        view! {
            <List direction=Direction::Horizontal spacing=0.0>
                <ListItem grow=1.0>
                    <PanZoomStage />
                </ListItem>
                <Frame width=100.0 />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));
    let beside = harness.rect(harness.find("stage")).max.x + 50.0;

    harness.finger(1, TouchPhase::Start, pos2(50.0, 150.0));
    harness.finger(2, TouchPhase::Start, pos2(150.0, 150.0));
    harness.move_fingers(pos2(90.0, 150.0), pos2(190.0, 150.0));
    harness.finger(2, TouchPhase::End, pos2(190.0, 150.0));
    harness.finger(1, TouchPhase::End, pos2(90.0, 150.0));
    harness.settle();
    let moved = camera.kept().get();
    assert!(moved.is_some());

    harness.finger(1, TouchPhase::Start, pos2(beside, 100.0));
    harness.finger(2, TouchPhase::Start, pos2(beside, 200.0));
    harness.finger(2, TouchPhase::End, pos2(beside, 200.0));
    harness.finger(1, TouchPhase::End, pos2(beside, 100.0));
    harness.settle();
    assert_eq!(camera.kept().get(), moved);
}
