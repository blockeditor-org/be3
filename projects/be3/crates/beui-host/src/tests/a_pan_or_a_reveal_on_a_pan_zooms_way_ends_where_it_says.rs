use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use crate::unstyled::{Camera, PanZoomView};

#[test]
fn a_pan_or_a_reveal_on_a_pan_zooms_way_ends_where_it_says() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));

    with_reactive_scope(harness.document_mut(), || camera.zoom(2.0));
    harness.frame(Vec::new());
    assert!(camera.scale().get() < 2.0);
    camera.pan(Vec2::new(20.0, 0.0));
    harness.settle();
    assert_eq!(camera.scale().get(), 2.0);
    assert_eq!(camera.clear().get().center(), pos2(-10.0, 0.0));

    with_reactive_scope(harness.document_mut(), || camera.zoom(0.5));
    harness.frame(Vec::new());
    camera.reveal(Rect::from_min_size(pos2(80.0, 20.0), Vec2::new(20.0, 20.0)));
    harness.settle();
    assert_eq!(
        camera.kept().get(),
        Some(PanZoomView::new(pos2(90.0, 30.0), 1.0))
    );
    assert_eq!(camera.clear().get().center(), pos2(90.0, 30.0));
}
