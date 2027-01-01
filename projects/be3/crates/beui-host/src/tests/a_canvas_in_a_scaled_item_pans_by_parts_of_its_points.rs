use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// They are no pixels there: rounded to them, what it holds would jump under a zoom.
#[test]
fn a_canvas_in_a_scaled_item_pans_by_parts_of_its_points() {
    let _root = crate::reactive::RootScope::new();
    let held = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Canvas view={Some(CanvasView::new(pos2(0.0, 0.0), 8.0))}>
                <CanvasItem x=5.0 y=4.0 width=20.0 height=20.0 scales=true>
                    <Canvas view={Some(CanvasView::new(pos2(2.25, -1.5), 1.0))}>
                        <CanvasItem x=1.0 y=3.0 width=6.0 height=6.0 scales=true>
                            <Frame @node_ref=&held width=6.0 height=6.0 />
                        </CanvasItem>
                    </Canvas>
                </CanvasItem>
            </Canvas>
        }
    });
    let mut harness = Harness::sized(document, vec2(800.0, 600.0));
    harness.frame(Vec::new());

    assert_eq!(harness.rect(held.get()).min, pos2(8.25 * 8.0, 5.5 * 8.0));
}
