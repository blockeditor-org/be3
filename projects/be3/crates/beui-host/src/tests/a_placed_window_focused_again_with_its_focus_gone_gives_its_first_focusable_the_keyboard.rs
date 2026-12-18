use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Where the platform opens only the windows it placed (an app's views), a window that loses
/// the keyboard and whose focused node goes meanwhile (a dock tab's body, built again each time
/// its tab is shown) gives its first focusable the keyboard when it is focused again, as a
/// window the host opens does.
#[test]
fn a_placed_window_focused_again_with_its_focus_gone_gives_its_first_focusable_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let shown = create_signal(true);
    let typed = create_signal(String::new());
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(300.0, 120.0)}
                placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
            >|_: WindowHandle|
                <Show
                    value={shown}
                    fallback={|| view! {
                        <Frame width=10.0 height=10.0 />
                    }}
                >
                    <styled::TextInput @test_id="input" value={typed} label="Notes" />
                </Show>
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

    harness.report_window(WindowReport::Focused {
        window,
        focused: false,
    });
    shown.set(false);
    harness.frame(Vec::new());
    shown.set(true);
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window,
        focused: true,
    });
    harness.frame(Vec::new());
    let input = harness.find("input");
    assert!(
        harness.document().focus_is_within(input),
        "the window focused again gives the keyboard to its first focusable"
    );
    harness.type_text("back");
    harness.frame(Vec::new());
    assert_eq!(typed.get_untracked(), "back");
}
