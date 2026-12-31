use super::*;
use crate::reactive::*;
use crate::unstyled::Camera;

#[test]
fn plus_and_minus_zoom_a_focused_pan_zoom_and_zero_resets_the_scale() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let stage = harness.find("stage");

    harness.key(Key::Tab, Modifiers::NONE);
    let scale = |harness: &Harness| {
        let document = harness.document();
        document.api::<Camera>(stage).scale().get()
    };
    harness.key(Key::Plus, Modifiers::NONE);
    let on_the_way = scale(&harness);
    assert!(
        (1.0..1.25).contains(&on_the_way),
        "it glides there: {on_the_way}"
    );
    harness.settle();
    let zoomed = harness
        .document()
        .api::<Camera>(stage)
        .kept()
        .get()
        .expect("it moved");
    assert!((zoomed.scale - 1.25).abs() < 0.001, "{zoomed:?}");
    assert_eq!(zoomed.center, pos2(0.0, 0.0));

    harness.key(Key::Minus, Modifiers::NONE);
    harness.settle();
    assert!((scale(&harness) - 1.0).abs() < 0.001);

    // Two steps at once go two steps.
    harness.key(Key::Plus, Modifiers::NONE);
    harness.key(Key::Plus, Modifiers::NONE);
    harness.settle();
    assert!((scale(&harness) - 1.5625).abs() < 0.001);

    // Pressed on the way there, it still ends at one.
    harness.key(Key::Plus, Modifiers::NONE);
    harness.key(Key::Zero, Modifiers::NONE);
    harness.settle();
    assert!((scale(&harness) - 1.0).abs() < 0.0001);

    // A finger that lands stops it where it is.
    harness.key(Key::Plus, Modifiers::NONE);
    harness.frame(Vec::new());
    harness.finger(1, TouchPhase::Start, pos2(300.0, 200.0));
    let stopped = scale(&harness);
    assert!((1.0..1.25).contains(&stopped) && stopped > 1.0, "{stopped}");
    harness.settle();
    assert_eq!(scale(&harness), stopped);
}
