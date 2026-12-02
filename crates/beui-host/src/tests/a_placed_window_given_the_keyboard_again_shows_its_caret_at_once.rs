use super::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Where the platform opens only the windows it placed, a window keeps its focus, and the caret
/// in it, while it is without the keyboard. Given the keyboard again, its caret shows at once,
/// as when it last moved, whatever point of its blink the time away left it at.
#[test]
fn a_placed_window_given_the_keyboard_again_shows_its_caret_at_once() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let value = create_signal(String::new());
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(300.0, 160.0)}
                placement={WindowPlacement::Host(HostPlacement("tab".to_owned()))}
            >|_: WindowHandle|
                <styled::TextInput @test_id="field" value={value} label="Field" />
            </Window>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.context().set_window_hosting(WindowHosting::Placed);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let at = harness.rect(harness.find("field")).center();
    press_in(&mut harness, window, at, true);
    press_in(&mut harness, window, at, false);
    let shapes = |output: &crate::native::FrameOutput| {
        output
            .window(window)
            .expect("the window paints")
            .shapes()
    };
    let shown = shapes(&harness.frame(Vec::new()));

    harness.report_window(WindowReport::Focused {
        window,
        focused: false,
    });
    harness.advance(BLINK);
    assert!(
        shapes(&harness.frame(Vec::new())) != shown,
        "half a blink later the caret is hidden"
    );
    harness.report_window(WindowReport::Focused {
        window,
        focused: true,
    });
    assert!(
        harness.document().focus_is_within(harness.find("field")),
        "the field has the keyboard again"
    );
    assert!(
        shapes(&harness.frame(Vec::new())) == shown,
        "and its caret shows at once"
    );
}
