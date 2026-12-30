use super::*;
use crate::painter::Shape;
use crate::primitives::*;
use crate::{Effect, EffectPart, Outline, Sides};

const RING: Color32 = Color32::from_rgb(200, 0, 0);

/// The ring of what has the keyboard is to be seen on glass, whose edge is border enough else.
#[test]
fn an_effect_stands_for_a_frames_plain_outline_but_not_for_one_over_it() {
    let _root = crate::reactive::RootScope::new();
    let over = create_signal(false);
    let document = build_node(move || {
        view! {
            <Frame
                effect={Some(Effect {
                    name: "ripples",
                    part: EffectPart::Pane {
                        params: [].into(),
                        reach: Sides::ZERO,
                        edge: false,
                    },
                })}
                outline={move || Some(Outline::new(RING, 2.0).over_effect(over.get()))}
            />
        }
    });
    let mut harness = Harness::new(document);
    let ringed = |output: &crate::native::FrameOutput| {
        let ring = |shape: &Shape| matches!(shape, Shape::Rect { color, .. } if *color == RING);
        output.main().shapes().iter().any(ring)
    };
    assert!(ringed(&harness.frame(Vec::new())));
    harness
        .context()
        .windows()
        .set_hosted_effect(crate::WindowId::MAIN, Some("ripples"));
    assert!(!ringed(&harness.frame(Vec::new())));
    over.set(true);
    assert!(ringed(&harness.frame(Vec::new())));
}
