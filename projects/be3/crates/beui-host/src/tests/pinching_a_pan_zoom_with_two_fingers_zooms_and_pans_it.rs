use super::*;
use crate::reactive::*;
use crate::unstyled::PanZoomApi;

#[test]
fn pinching_a_pan_zoom_with_two_fingers_zooms_and_pans_it() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let item = harness.find("item");
    let corner = pos2(300.0, 200.0);
    let scale = |harness: &Harness| {
        let document = harness.document();
        let stage = harness.find("stage");
        document.api::<PanZoomApi>(stage).view().get().scale
    };

    harness.finger(1, TouchPhase::Start, pos2(250.0, 200.0));
    harness.finger(2, TouchPhase::Start, pos2(350.0, 200.0));
    // Near how far apart they began, they pan at the zoom they began at.
    harness.move_fingers(pos2(270.0, 200.0), pos2(380.0, 200.0));
    assert_eq!(scale(&harness), 1.0);
    assert!(
        harness.rect(item).max.distance(pos2(325.0, 200.0)) < 0.01,
        "the pan is under them all along: {:?}",
        harness.rect(item).max
    );

    harness.move_fingers(pos2(200.0, 200.0), pos2(400.0, 200.0));
    assert!(scale(&harness) < 1.5, "the zoom comes in over a moment");
    harness.settle();

    assert!((scale(&harness) - 2.0).abs() < 0.01);
    assert!(
        harness.rect(item).max.distance(corner) < 0.01,
        "the corner between the fingers moved to {:?}",
        harness.rect(item).max
    );

    harness.move_fingers(pos2(240.0, 200.0), pos2(440.0, 200.0));
    harness.frame(Vec::new());

    assert!((scale(&harness) - 2.0).abs() < 0.01);
    assert!(
        harness.rect(item).max.distance(pos2(340.0, 200.0)) < 0.01,
        "the two finger pan moved the corner to {:?}",
        harness.rect(item).max
    );

    // Back near how far apart they began, it comes back to that zoom.
    harness.move_fingers(pos2(290.0, 200.0), pos2(390.0, 200.0));
    assert!(scale(&harness) > 1.0, "over a moment too");
    harness.settle();
    assert!((scale(&harness) - 1.0).abs() < 0.001);
}
