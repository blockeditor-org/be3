use super::*;
use crate::native::with_reactive_scope;
use crate::unstyled::{Camera, PanZoomView};

/// A map's street, where the world is wider than an `f32` tells a point apart in.
#[test]
fn a_pan_zoom_deep_in_a_world_goes_a_point_with_each_point_it_is_panned() {
    let _root = crate::reactive::RootScope::new();
    let made = create_signal(None::<Camera>);
    let document = build_node(move || {
        let camera = Camera::new(None)
            .fits_to(32768.0)
            .anchored(|looked| looked.center.map(|at| at.floor()));
        made.set(Some(camera));
        view! {
            <unstyled::PanZoom camera>
                <Frame />
            </unstyled::PanZoom>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 300.0));
    let camera = made.get_untracked().expect("it was built");
    let deep = PanZoomView {
        center: [812.300_000_1, 377.700_000_2],
        scale: 32768.0,
    };
    with_reactive_scope(harness.document_mut(), || camera.keep(Some(deep)));
    harness.frame(Vec::new());
    let place = with_reactive_scope(harness.document_mut(), || {
        camera.to_world(pos2(100.0, 100.0))
    });
    for step in 1..=5 {
        with_reactive_scope(harness.document_mut(), || camera.pan(Vec2::new(1.0, 0.0)));
        harness.frame(Vec::new());
        let at = with_reactive_scope(harness.document_mut(), || camera.to_window(place));
        let to = pos2(100.0 + step as f32, 100.0);
        assert!((at - to).length() < 0.05, "at {at:?}, not {to:?}");
    }
    with_reactive_scope(harness.document_mut(), || camera.zoom(4.0));
    harness.settle();
    assert_eq!(camera.scale().get(), 32768.0, "it is as deep as it goes");
}
