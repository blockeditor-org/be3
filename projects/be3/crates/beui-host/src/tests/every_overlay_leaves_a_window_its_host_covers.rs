use super::*;
use crate::primitives::{Frame, Overlay};
use crate::reactive::*;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn every_overlay_leaves_a_window_its_host_covers() {
    let _root = RootScope::new();
    let body = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Overlay
                anchor={OverlayAnchor::Rect(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)))}
                placement=Placement::InsideBottom
                open=true
            >||
                <Frame @node_ref=&body width=40.0 height=20.0 />
            </Overlay>
        }
    });
    let mut harness = Harness::sized(document, vec2(400.0, 300.0));
    give_layer_space(&mut harness);
    harness.settle();
    assert!(
        harness.document().escaped_layers().is_empty(),
        "what sits inside its window stays there"
    );
    let inside = harness.rect(body.get());

    let covered = crate::LayerSpace {
        covered: true,
        ..LAYER_SPACE
    };
    harness
        .context()
        .windows()
        .set_layer_space(WindowId::MAIN, Some(covered));
    harness.frame(Vec::new());
    harness.settle();
    assert_eq!(
        harness.document().escaped_layers().len(),
        1,
        "but not under what its host draws over the window"
    );
    assert_eq!(harness.rect(body.get()), inside, "where it was");
}
