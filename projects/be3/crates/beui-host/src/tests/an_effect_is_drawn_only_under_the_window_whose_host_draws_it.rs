use super::*;
use crate::primitives::*;
use crate::{Effect, EffectPart, Sides, WindowId};

/// An app draws a page its host has no glass under and the page's bar, which it has, in one document.
#[test]
fn an_effect_is_drawn_only_under_the_window_whose_host_draws_it() {
    let _root = crate::reactive::RootScope::new();
    let bar = WindowId::next();
    let pane = || {
        Some(Effect {
            name: "ripples",
            part: EffectPart::Pane {
                params: [].into(),
                reach: Sides::ZERO,
                edge: false,
            },
        })
    };
    let document = build_node(move || {
        view! {
            <Layers>
                <Frame height=40.0 effect={pane()} />
                <Window id={bar} size={vec2(200.0, 40.0)}>|_: WindowHandle|
                    <Frame height=40.0 effect={pane()} />
                </Window>
            </Layers>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let mut panes = |of: Option<WindowId>| {
        for window in [WindowId::MAIN, bar] {
            let effect = (of == Some(window)).then_some("ripples");
            let context = harness.context();
            context.windows().set_hosted_effect(window, effect);
        }
        harness.frame(Vec::new());
        [WindowId::MAIN, bar].map(|window| panes_in(harness.document(), window).len())
    };
    assert_eq!(panes(None), [0, 0]);
    assert_eq!(panes(Some(bar)), [0, 1]);
    assert_eq!(panes(Some(WindowId::MAIN)), [1, 0]);
}
