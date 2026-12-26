use super::*;
use crate::primitives::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// A placed window given the keyboard back while the focus never left it forgets what it kept
/// when it lost it: once the person blurs it on purpose, the next time the window gets the
/// keyboard it falls back to its first focusable, not to the field it kept long before.
#[test]
fn a_placed_window_focused_again_while_it_holds_the_focus_forgets_what_it_kept() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(300.0, 120.0)}
                placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
            >|_: WindowHandle|
                <List spacing=0.0>
                    <styled::TextInput @test_id="first" value="" label="Title" />
                    <styled::TextInput @test_id="input" value="" label="Notes" />
                </List>
            </Window>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let input = harness.find("input");
    let at = harness.rect(input).center();
    press_in(&mut harness, window, at, true);
    press_in(&mut harness, window, at, false);
    assert!(harness.document().focus_is_within(input));

    let focus = |harness: &mut Harness, focused: bool| {
        harness.report_window(WindowReport::Focused { window, focused });
        harness.frame(Vec::new());
    };
    focus(&mut harness, false);
    focus(&mut harness, true);
    assert!(harness.document().focus_is_within(input));

    harness.document_mut().blur();
    harness.frame(Vec::new());
    focus(&mut harness, false);
    focus(&mut harness, true);
    assert!(
        !harness.document().focus_is_within(input),
        "the field the person left is not focused again"
    );
    let first = harness.find("first");
    assert!(
        harness.document().focus_is_within(first),
        "the window's first focusable is"
    );
}
