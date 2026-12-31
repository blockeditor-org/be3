use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use crate::unstyled::Camera;
use std::time::Duration;

#[test]
fn a_pan_zoom_thrown_runs_on_until_a_finger_lands() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));
    let at = |harness: &mut Harness, world: Pos2| {
        with_reactive_scope(harness.document_mut(), || camera.to_window(world))
    };
    let throw = |harness: &mut Harness, velocity: Vec2| {
        with_reactive_scope(harness.document_mut(), || camera.throw(velocity));
    };

    let grabbed = with_reactive_scope(harness.document_mut(), || {
        let grabbed = camera.to_world(pos2(100.0, 100.0));
        camera.drag(grabbed, pos2(130.0, 90.0));
        grabbed
    });
    harness.frame(Vec::new());
    assert_eq!(at(&mut harness, grabbed), pos2(130.0, 90.0));

    let released = at(&mut harness, Pos2::ZERO);
    throw(&mut harness, vec2(600.0, -300.0));
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    let gone = at(&mut harness, Pos2::ZERO) - released;
    assert!(
        gone.x > 5.0 && (gone.x + gone.y * 2.0).abs() < 0.5,
        "{gone:?}"
    );
    assert!(camera.thrown());

    harness.finger(1, TouchPhase::Start, pos2(150.0, 150.0));
    let caught = at(&mut harness, Pos2::ZERO);
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    assert_eq!(at(&mut harness, Pos2::ZERO), caught);
    assert!(!camera.thrown());
    harness.finger(1, TouchPhase::End, pos2(150.0, 150.0));

    throw(&mut harness, vec2(600.0, 0.0));
    harness.settle();
    assert!(!camera.thrown(), "it comes to rest by itself");
    throw(&mut harness, vec2(1.0, 0.0));
    assert!(!camera.thrown(), "and one let go of at rest stays");
}
