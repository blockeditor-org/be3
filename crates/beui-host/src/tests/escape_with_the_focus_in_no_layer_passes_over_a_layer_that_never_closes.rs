use super::*;
use crate::reactive::*;
use crate::Dismiss;
use crate::unstyled::LayerPolicy;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn escape_with_the_focus_in_no_layer_passes_over_a_layer_that_never_closes() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let toasts = create_signal(false);
    let dismissed = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <beui::unstyled::Overlay
                    anchor=OverlayAnchor::Point(pos2(10.0, 10.0))
                    placement=Placement::At
                    policy=LayerPolicy::Pass
                    contains_focus=false
                    open={open}
                    on_dismiss={move |reason: Dismiss| {
                        dismissed.update(|dismissed| dismissed.push(reason));
                        open.set(false);
                    }}
                >
                    <Frame width=40.0 height=30.0 />
                </beui::unstyled::Overlay>
                // A toast stack: it passes input around it and nothing closes it.
                <beui::unstyled::Overlay
                    anchor=OverlayAnchor::Point(pos2(60.0, 10.0))
                    placement=Placement::At
                    policy=LayerPolicy::Pass
                    contains_focus=false
                    open={toasts}
                >
                    <Frame width=40.0 height=30.0 />
                </beui::unstyled::Overlay>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    open.set(true);
    harness.frame(Vec::new());
    toasts.set(true);
    harness.frame(Vec::new());
    assert_eq!(harness.document().focused_node(), None);

    harness.key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        dismissed.get_untracked(),
        [Dismiss::Escape],
        "Escape reaches the popover beneath the toasts"
    );
}
