use be_lib_window_system::app::SafeArea;

use super::*;
use crate::primitives::Frame;
use crate::reactive::*;

const FOOT: f32 = 48.0;
const SIZE: Vec2 = Vec2::new(400.0, 600.0);

/// A sheet's surface goes on to near the edge of the screen, under the system's bar, with what it holds
/// clear of that: in a window of its own, and in a host's, which says how far its screen goes on
/// past where layers may go.
#[test]
fn a_sheet_reaches_under_what_covers_its_windows_foot() {
    let sheet = |body: NodeRef| {
        build_node(move || {
            view! {
                <ModalSheet open=true detent=Detent::Fit on_dismiss={|| {}}>
                    <Frame @node_ref=&body height=120.0 />
                </ModalSheet>
            }
        })
    };

    let _root = RootScope::new();
    let body = NodeRef::new();
    let mut harness = Harness::sized(sheet(body), SIZE);
    harness.safe_area = SafeArea {
        bottom: FOOT,
        ..SafeArea::default()
    };
    harness.settle();
    let held = harness.rect(body.get());
    assert_eq!(held.bottom(), SIZE.y - FOOT);
    let shapes = harness.frame(Vec::new()).main().shapes();
    let under = shapes.iter().any(|shape| match shape {
        Shape::Rect { rect, .. } => rect.top() > 0.0 && rect.bottom() >= SIZE.y - 8.0,
        _ => false,
    });
    assert!(under, "its surface goes on beneath what covers the foot");

    let hosted = NodeRef::new();
    let mut harness = Harness::sized(sheet(hosted), SIZE);
    let clear = Rect::from_min_size(Pos2::ZERO, SIZE - vec2(0.0, FOOT));
    let space = crate::LayerSpace {
        bounds: clear,
        insets: Sides::ZERO.bottom(FOOT),
        ..LAYER_SPACE
    };
    let windows = harness.context().windows();
    windows.set_layer_space(crate::WindowId::MAIN, Some(space));
    harness.settle();
    let layers = harness.document().escaped_layers();
    let whole = Rect::from_min_size(Pos2::ZERO, SIZE);
    assert_eq!(layers[0].rect, whole);
    assert_eq!(layers[0].scrim.expect("it dims").rect, whole);
    assert_eq!(layers[0].painted, vec![whole]);
    let held = LAYER_SPACE.to_host.rect(harness.rect(hosted.get()));
    assert_eq!(held.bottom(), clear.bottom());
}
