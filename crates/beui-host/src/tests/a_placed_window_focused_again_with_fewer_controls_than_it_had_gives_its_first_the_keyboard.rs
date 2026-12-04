use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// A placed window whose content, built again while it had not the keyboard, has fewer
/// focusables than the place of the one it had focused gives its first focusable the keyboard,
/// as a window with nothing kept does: the second of two fields had it, and one field is left.
#[test]
fn a_placed_window_focused_again_with_fewer_controls_than_it_had_gives_its_first_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let both = create_signal(true);
    let (first, second) = (create_signal(String::new()), create_signal(String::new()));
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(300.0, 160.0)}
                placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
            >|_: WindowHandle|
                <Show
                    value={both}
                    fallback={move || view! {
                        <styled::TextInput @test_id="only" value={first} label="Only" />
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
    both.set(false);
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window,
        focused: true,
    });
    harness.frame(Vec::new());
    assert!(
        harness.document().focus_is_within(harness.find("only")),
        "the one field left has the keyboard"
    );
}
