use super::*;
use crate::painter::Shape;
use crate::primitives::*;
use crate::{Corners, Glass, GlassLook, WindowId};

const PIECE: Color32 = Color32::from_rgb(40, 60, 80);
const SEAM: Color32 = Color32::from_rgb(200, 0, 0);

fn painted(output: &crate::native::FrameOutput, color: Color32) -> usize {
    let filled =
        |shape: &&Shape| matches!(shape, Shape::Rect { color: painted, .. } if *painted == color);
    output.main().shapes().iter().filter(filled).count()
}

fn punched(output: &crate::native::FrameOutput) -> Vec<Rect> {
    let main = output.main();
    main.shapes()
        .iter()
        .filter_map(|shape| match shape {
            Shape::Punch { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

/// A frame made of glass is a hole for its host to draw it under, and so is what shows between
/// pieces of glass, in the same places as without glass.
#[test]
fn a_frame_is_glass_its_host_draws_and_a_plain_fill_where_none_does() {
    let _root = crate::reactive::RootScope::new();
    let (piece, seam) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <Frame @node_ref=&seam fill=SEAM behind=true>
                <List spacing=0.0>
                    <Frame
                        @node_ref=&piece
                        height=40.0
                        fill=PIECE
                        glass={Some(Glass::from(GlassLook { plate: Some([0; 3]), ..GlassLook::CLEAR }))}
                        radius={Corners::top(6.0)}
                    />
                </List>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    let solid = harness.frame(Vec::new());
    let place = harness.document().node_rect(piece.get());
    assert_eq!((painted(&solid, PIECE), painted(&solid, SEAM)), (1, 1));
    assert_eq!(punched(&solid), []);

    harness.context().windows().set_hosts_glass(true);
    let glazed = harness.frame(Vec::new());
    assert_eq!((painted(&glazed, PIECE), painted(&glazed, SEAM)), (0, 0));
    assert_eq!(harness.document().node_rect(piece.get()), place);
    let around = harness.document().node_rect(seam.get());
    assert_eq!(
        punched(&glazed),
        Vec::from_iter([around, place].into_iter().flatten())
    );

    let panes = harness.document().glass_panes(WindowId::MAIN);
    let [(node, pane)] = panes.as_slice() else {
        panic!("one frame is glass, not {panes:?}");
    };
    assert_eq!((*node, Some(pane.rect)), (piece.get(), place));
    assert_eq!(pane.radii, [6.0, 6.0, 0.0, 0.0]);
    assert_eq!(pane.look.plate, Some([40, 60, 80]), "a plate has its fill");
}
