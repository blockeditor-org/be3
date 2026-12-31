use super::*;
use crate::reactive::*;
use crate::unstyled::Camera;

#[test]
fn a_finger_spread_from_a_still_one_zooms_a_pan_zoom() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));

    harness.finger(1, TouchPhase::Start, pos2(150.0, 150.0));
    harness.finger(2, TouchPhase::Start, pos2(250.0, 150.0));
    harness.finger(2, TouchPhase::Move, pos2(350.0, 150.0));
    harness.settle();

    let scale = camera.scale().get();
    assert!((scale - 2.0).abs() < 0.01, "a still thumb: {scale}");
}
