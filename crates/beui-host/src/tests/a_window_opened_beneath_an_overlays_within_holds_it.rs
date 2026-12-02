use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{OverlaysWithin, Window};
use beui::WindowHandle;

#[test]
fn a_window_opened_beneath_an_overlays_within_holds_it() {
    let _root = crate::reactive::RootScope::new();
    // A bar's band, which stays out while anything opened from it is open: a power dialog is a
    // window opened from the status bar.
    let within = OverlaysWithin::new();
    let open = create_signal(false);
    let document = build_node(move || {
        provide_context(within);
        view! {
            <List spacing=0.0>
                <Window id={None} size={vec2(80.0, 40.0)} blocks=true open={open}>|_: WindowHandle| {
                    view! {
                        <Frame width=80.0 height=40.0 />
                    }
                }</Window>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    assert!(!within.any());
    with_installed(harness.document_mut(), |_| open.set(true));
    harness.frame(Vec::new());
    assert!(within.any(), "an open window holds what it was opened from");
    with_installed(harness.document_mut(), |_| open.set(false));
    harness.frame(Vec::new());
    assert!(!within.any(), "and lets go once closed");
}
