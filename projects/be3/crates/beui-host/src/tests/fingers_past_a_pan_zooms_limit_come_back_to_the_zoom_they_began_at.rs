use super::*;
use crate::reactive::*;
use crate::unstyled::{MAX_SCALE, PanZoomApi};

#[test]
fn fingers_past_a_pan_zooms_limit_come_back_to_the_zoom_they_began_at() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let scale = |harness: &Harness| {
        let document = harness.document();
        let stage = harness.find("stage");
        document.api::<PanZoomApi>(stage).view().get().scale
    };
    let apart = |harness: &mut Harness, half: f32| {
        harness.move_fingers(pos2(300.0 - half, 200.0), pos2(300.0 + half, 200.0));
        harness.settle();
        scale(harness)
    };
    harness.finger(1, TouchPhase::Start, pos2(295.0, 200.0));
    harness.finger(2, TouchPhase::Start, pos2(305.0, 200.0));
    let near = apart(&mut harness, 100.0);
    assert!((near - 20.0).abs() < 0.1, "{near}");

    // One of them lifts and another lands: the two hold that zoom.
    harness.finger(2, TouchPhase::End, pos2(400.0, 200.0));
    harness.finger(3, TouchPhase::Start, pos2(300.0, 200.0));
    harness.settle();
    assert_eq!(scale(&harness), near);
    harness.finger(3, TouchPhase::Move, pos2(400.0, 200.0));
    harness.settle();
    assert!((scale(&harness) - MAX_SCALE).abs() < 0.01);
    harness.finger(3, TouchPhase::Move, pos2(300.0, 200.0));
    harness.settle();
    assert!((scale(&harness) - near).abs() < 0.01, "{}", scale(&harness));
}
