use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use crate::unstyled::{Camera, PanZoomView};

#[test]
fn a_pan_zoom_looks_where_its_caller_says() {
    let document = build_node(move || {
        view! {
            <PanZoomStage />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = harness.document().api::<Camera>(harness.find("stage"));

    camera.keep(Some(PanZoomView::new(pos2(50.0, 25.0), 2.0)));
    harness.frame(Vec::new());

    assert_eq!(
        harness.rect(harness.find("item")),
        Rect::from_min_size(pos2(100.0, 100.0), Vec2::new(200.0, 100.0))
    );
    let (shown, held) = with_reactive_scope(harness.document_mut(), || {
        let shown = camera.to_window(pos2(100.0, 50.0));
        (shown, camera.to_world(shown))
    });
    assert_eq!((shown, held), (pos2(300.0, 200.0), pos2(100.0, 50.0)));
}
