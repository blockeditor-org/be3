use super::*;
use crate::primitives::*;
use crate::unstyled::Window;
use crate::{HostPlacement, Input, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Of two placed windows of one document, one has the keyboard only while its host says it is
/// that one: the document having the keyboard for the other (a dialog of the same app) is not
/// this window's, nor is the moment between the document getting the keyboard and its host
/// naming the window.
#[test]
fn a_window_has_the_keyboard_only_once_its_host_names_it() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window
                    id={one}
                    size={vec2(300.0, 120.0)}
                    placement={WindowPlacement::Host(HostPlacement("one".to_owned()))}
                >|_: WindowHandle|
                    <styled::TextInput value="" label="Title" />
                </Window>
                <Window
                    id={two}
                    size={vec2(300.0, 120.0)}
                    placement={WindowPlacement::Host(HostPlacement("two".to_owned()))}
                >|_: WindowHandle|
                    <styled::TextInput value="" label="Search" />
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    harness.frame(vec![Input::Focus(false)]);
    harness.frame(Vec::new());
    let has = |harness: &Harness, window: WindowId| harness.document().window_has_keyboard(window);
    assert!(!has(&harness, one) && !has(&harness, two));

    harness.frame(vec![Input::Focus(true)]);
    assert!(
        !has(&harness, one) && !has(&harness, two),
        "the document has the keyboard, but its host has named no window yet"
    );
    harness.report_window(WindowReport::Focused {
        window: two,
        focused: true,
    });
    harness.frame(Vec::new());
    assert!(has(&harness, two), "the window its host named has it");
    assert!(
        !has(&harness, one),
        "the other window of the document does not"
    );

    harness.report_window(WindowReport::Focused {
        window: two,
        focused: false,
    });
    harness.report_window(WindowReport::Focused {
        window: one,
        focused: true,
    });
    harness.frame(Vec::new());
    assert!(
        has(&harness, one) && !has(&harness, two),
        "the keyboard moved to the first"
    );
}
