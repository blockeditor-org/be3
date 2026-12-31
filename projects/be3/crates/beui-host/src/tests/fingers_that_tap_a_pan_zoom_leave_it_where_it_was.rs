use super::*;
use crate::reactive::*;
use crate::unstyled::Camera;

#[test]
fn fingers_that_tap_a_pan_zoom_leave_it_where_it_was() {
    let _root = crate::reactive::RootScope::new();
    let taps = create_signal(Vec::<(usize, bool)>::new());
    let api = ComponentRef::<Camera>::new();
    let document = build_node(move || {
        on_finger_tap(move |fingers: usize| {
            let back = api.get().kept().get_untracked().is_none();
            taps.update(|taps| taps.push((fingers, back)));
            true
        });
        view! {
            <PanZoomStage api />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));

    // Two fingers that wobble as they tap.
    harness.finger(1, TouchPhase::Start, pos2(150.0, 150.0));
    harness.finger(2, TouchPhase::Start, pos2(250.0, 150.0));
    harness.move_fingers(pos2(152.0, 151.0), pos2(252.0, 151.0));
    harness.finger(2, TouchPhase::End, pos2(252.0, 151.0));
    harness.finger(1, TouchPhase::End, pos2(152.0, 151.0));
    harness.settle();
    assert_eq!(
        taps.get_untracked(),
        vec![(2, true)],
        "who hears the tap finds it back where it was"
    );
    assert_eq!(camera.kept().get(), None);

    harness.finger(1, TouchPhase::Start, pos2(150.0, 150.0));
    harness.finger(2, TouchPhase::Start, pos2(250.0, 150.0));
    harness.move_fingers(pos2(190.0, 150.0), pos2(290.0, 150.0));
    harness.finger(2, TouchPhase::End, pos2(290.0, 150.0));
    harness.finger(1, TouchPhase::End, pos2(190.0, 150.0));
    harness.settle();
    assert_eq!(taps.get_untracked().len(), 1);
    assert!(camera.kept().get().is_some(), "two that pan it move it");
}
