use super::*;
use crate::native::with_reactive_scope;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::unstyled::Camera;

#[test]
fn a_pan_zoom_fits_its_world_until_it_is_moved() {
    let _root = crate::reactive::RootScope::new();
    let fit = create_signal(Some(Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(800.0, 200.0),
    )));
    let bar = create_signal(0.0_f32);
    let document = build_node(move || {
        view! {
            <Frame padding={move || crate::Sides::new(bar.get(), 0.0, 0.0, 0.0)}>
                <PanZoomStage fit />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (stage, item) = (harness.find("stage"), harness.find("item"));
    let camera = harness.document().api::<Camera>(stage);

    assert_eq!(camera.scale().get(), 0.5, "400 points show 800");
    assert_eq!(harness.rect(item).min, pos2(0.0, 100.0));

    bar.set(200.0);
    harness.frame(Vec::new());
    assert_eq!(
        camera.scale().get(),
        0.25,
        "what the bar leaves clear shows it"
    );
    assert_eq!(harness.rect(item).min, pos2(200.0, 125.0));
    assert_eq!(
        harness.rect(stage).min,
        Pos2::ZERO,
        "it is drawn beneath the bar too"
    );
    assert_eq!(camera.clear().get().min.x, 0.0);
    assert_eq!(camera.drawn().get().min.x, -800.0);

    fit.set(Some(Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(100.0, 50.0),
    )));
    harness.frame(Vec::new());
    assert_eq!(camera.scale().get(), 1.0, "a small world is not enlarged");

    camera.pan(Vec2::new(10.0, 0.0));
    harness.frame(Vec::new());
    let moved = camera.kept().get();
    assert!(moved.is_some());
    fit.set(Some(Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(800.0, 200.0),
    )));
    harness.frame(Vec::new());
    assert_eq!(camera.scale().get(), 1.0, "it stays where it was moved");
    assert_eq!(camera.kept().get(), moved);

    with_reactive_scope(harness.document_mut(), || camera.fit());
    harness.settle();
    assert_eq!(camera.scale().get(), 0.25);
    assert_eq!(camera.kept().get(), None, "it follows its fit again");
}
