use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Scroll;

#[test]
fn a_mouse_nears_a_scrolls_bar_over_its_own_width_in_a_zoomed_canvas() {
    let _root = RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Canvas view={Some(CanvasView::new(Pos2::ZERO, 2.0))}>
                <CanvasItem x=10.0 y=10.0 width=150.0 height=100.0 scales=true>
                    <Scroll @node_ref=&scroll>
                        <Frame height=2000.0 />
                    </Scroll>
                </CanvasItem>
            </Canvas>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let bar = harness.rect(scrollbar_of(&harness, scroll.get()));
    let track = track_within(&harness, scrollbar_of(&harness, scroll.get()));
    for (beside, shows) in [(-4.0, false), (4.0, true)] {
        harness.frame(vec![Input::PointerMoved(pos2(
            bar.left() + beside,
            bar.bottom() - 4.0,
        ))]);
        let output = harness.frame(Vec::new());
        assert_eq!(
            thumb_painted(&output, track),
            shows,
            "{beside} from the bar's edge"
        );
    }
}
