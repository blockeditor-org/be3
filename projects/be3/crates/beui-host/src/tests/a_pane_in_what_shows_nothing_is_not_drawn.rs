use super::*;
use crate::primitives::*;
use crate::{Effect, EffectPart, Sides, WindowId};

/// A dock's window hidden while what it holds is shown elsewhere leaves no glass where it was.
#[test]
fn a_pane_in_what_shows_nothing_is_not_drawn() {
    let _root = crate::reactive::RootScope::new();
    let opacity = create_signal(0.5);
    let document = build_node(move || {
        view! {
            <Frame opacity>
                <Frame
                    height=40.0
                    effect={Some(Effect {
                        name: "ripples",
                        part: EffectPart::Pane {
                            params: [].into(),
                            reach: Sides::ZERO,
                            edge: false,
                        },
                    })}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness
        .context()
        .windows()
        .set_hosted_effect(crate::WindowId::MAIN, Some("ripples"));
    let mut shown = |at: f32| {
        opacity.set(at);
        harness.frame(Vec::new());
        panes_in(harness.document(), WindowId::MAIN).len()
    };
    assert_eq!([0.5, 0.0, 1.0].map(&mut shown), [1, 0, 1]);
}
