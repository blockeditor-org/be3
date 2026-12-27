use super::*;
use crate::painter::Shape;
use crate::primitives::*;
use crate::{Corners, Effect, EffectPart, Sides, WindowId};

const PIECE: Color32 = Color32::from_rgb(40, 60, 80);
const SEAM: Color32 = Color32::from_rgb(200, 0, 0);

fn ripples(part: EffectPart) -> Option<Effect> {
    Some(Effect {
        name: "ripples",
        part,
    })
}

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

/// A pane of an effect is a hole for its host to draw it under, and so is what shows between panes
/// of it, shaded by its fill, in the same places as without it. Another effect being drawn changes nothing.
#[test]
fn a_frame_is_an_effect_its_host_draws_and_a_plain_fill_where_none_does() {
    let _root = crate::reactive::RootScope::new();
    let (piece, seam) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <Frame @node_ref=&seam fill=SEAM effect={ripples(EffectPart::Gap { shade: 0.5 })}>
                <List spacing=0.0>
                    <Frame
                        @node_ref=&piece
                        height=40.0
                        fill=PIECE
                        effect={ripples(EffectPart::Pane {
                            params: [7, 8].into(),
                            reach: Sides::ZERO,
                        })}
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

    harness.context().windows().set_hosted_effects(&["glass"]);
    let other = harness.frame(Vec::new());
    assert_eq!((painted(&other, PIECE), painted(&other, SEAM)), (1, 1));
    assert_eq!(harness.document().effect_panes(WindowId::MAIN), []);

    harness.context().windows().set_hosted_effects(&["ripples"]);
    let rippled = harness.frame(Vec::new());
    assert_eq!((painted(&rippled, PIECE), painted(&rippled, SEAM)), (0, 0));
    assert_eq!(painted(&rippled, SEAM.scale_alpha(0.5)), 1);
    assert_eq!(harness.document().node_rect(piece.get()), place);
    let around = harness.document().node_rect(seam.get());
    assert_eq!(
        punched(&rippled),
        Vec::from_iter([around, place].into_iter().flatten())
    );

    let panes = harness.document().effect_panes(WindowId::MAIN);
    let [(node, name, pane)] = panes.as_slice() else {
        panic!("one frame is a pane, not {panes:?}");
    };
    assert_eq!((*node, Some(pane.rect)), (piece.get(), place));
    assert_eq!(pane.radii, [6.0, 6.0, 0.0, 0.0]);
    assert_eq!(*name, "ripples");
    assert_eq!((pane.fill, &*pane.params), ([40, 60, 80, 255], &[7, 8][..]));
}
