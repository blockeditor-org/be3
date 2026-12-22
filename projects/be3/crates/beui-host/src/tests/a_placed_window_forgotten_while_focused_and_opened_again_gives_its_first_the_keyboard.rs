use super::*;
use crate::native::with_document;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Where the platform opens only the windows it placed, a window closed for good while a control
/// in it has the keyboard (`Document::forget_window`) keeps nothing of it: opened again under its
/// id and given the keyboard, its first focusable takes it, as in any window opened afresh, not
/// the one in the place that had it.
#[test]
fn a_placed_window_forgotten_while_focused_and_opened_again_gives_its_first_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let open = create_signal(true);
    let (first, second) = (create_signal(String::new()), create_signal(String::new()));
    let document = build_node(move || {
        // Closed for good as it goes, as be-sdk-beui says of a dock tab's window as the tab closes.
        create_effect(move || {
            if !open.get() {
                untrack(|| with_document(|document| document.forget_window(window)));
            }
        });
        view! {
            <Frame width=10.0 height=10.0>
                <Show
                    value={open}
                    fallback={|| view! {
                        <Frame />
                    }}
                >
                    <Window
                        id={window}
                        size={vec2(300.0, 160.0)}
                        placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
                    >|_: WindowHandle|
                        <List spacing=8.0>
                            <styled::TextInput @test_id="first" value={first} label="First" />
                            <styled::TextInput @test_id="second" value={second} label="Second" />
                        </List>
                    </Window>
                </Show>
            </Frame>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let at = harness.rect(harness.find("second")).center();
    press_in(&mut harness, window, at, true);
    press_in(&mut harness, window, at, false);
    assert!(harness.document().focus_is_within(harness.find("second")));

    open.set(false);
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Closed(window));
    harness.frame(Vec::new());
    open.set(true);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window,
        focused: true,
    });
    harness.frame(Vec::new());
    assert!(
        harness.document().focus_is_within(harness.find("first")),
        "the window opened again gives its first focusable the keyboard"
    );
}
