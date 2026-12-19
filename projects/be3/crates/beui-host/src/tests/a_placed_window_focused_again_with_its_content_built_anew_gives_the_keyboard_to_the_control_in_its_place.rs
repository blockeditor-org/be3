use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Where the platform opens only the windows it placed (an app's views), a window that loses
/// the keyboard and whose content is built again meanwhile (a dock tab's body, built anew each
/// time its tab is shown) gives the keyboard back to the control in the same place among its
/// focusables, not to its first: the second of two fields, here.
#[test]
fn a_placed_window_focused_again_with_its_content_built_anew_gives_the_keyboard_to_the_control_in_its_place()
 {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let shown = create_signal(true);
    let (first, second) = (create_signal(String::new()), create_signal(String::new()));
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(300.0, 160.0)}
                placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
            >|_: WindowHandle|
                <Show
                    value={shown}
                    fallback={|| view! {
                        <Frame width=10.0 height=10.0 />
                    }}
                >
                    <List spacing=8.0>
                        <styled::TextInput @test_id="first" value={first} label="First" />
                        <styled::TextInput @test_id="second" value={second} label="Second" />
                    </List>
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
    let at = harness.rect(harness.find("second")).center();
    press_in(&mut harness, window, at, true);
    press_in(&mut harness, window, at, false);
    assert!(harness.document().focus_is_within(harness.find("second")));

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
    assert!(
        harness.document().focus_is_within(harness.find("second")),
        "the field in the same place, built again, has the keyboard"
    );
    harness.type_text("back");
    harness.frame(Vec::new());
    assert_eq!(second.get_untracked(), "back");
    assert_eq!(first.get_untracked(), "");
}
