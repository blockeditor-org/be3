use super::*;
use crate::primitives::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement, WindowReport};

/// Two placed windows of one document each keep their own focus, as OS windows do: the
/// keyboard given to the second leaves the field focused in the first kept for it, which reads
/// as that window's focus while the second holds the keyboard (`kept_focus_within`), and comes
/// back to it once the keyboard returns.
#[test]
fn a_window_given_the_keyboard_leaves_another_windows_focus_kept_until_it_returns() {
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
                    <List @test_id="one" spacing=0.0>
                        <styled::TextInput @test_id="first" value="" label="Title" />
                        <styled::TextInput @test_id="notes" value="" label="Notes" />
                    </List>
                </Window>
                <Window
                    id={two}
                    size={vec2(300.0, 120.0)}
                    placement={WindowPlacement::Host(HostPlacement("two".to_owned()))}
                >|_: WindowHandle|
                    <List @test_id="two" spacing=0.0>
                        <styled::TextInput @test_id="search" value="" label="Search" />
                    </List>
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let notes = harness.find("notes");
    let at = harness.rect(notes).center();
    press_in(&mut harness, one, at, true);
    press_in(&mut harness, one, at, false);
    assert!(harness.document().focus_is_within(notes));
    let held_notes = harness.document().input().focused();
    let first_window = harness.find("one");

    let focus = |harness: &mut Harness, window: WindowId, focused: bool| {
        harness.report_window(WindowReport::Focused { window, focused });
        harness.frame(Vec::new());
    };
    // The keyboard goes to the second window: the host says the first lost it before the second
    // got it.
    focus(&mut harness, one, false);
    focus(&mut harness, two, true);
    let search = harness.find("search");
    assert!(
        harness.document().focus_is_within(search),
        "the second window's field has the focus"
    );
    let held_search = harness.document().input().focused();
    assert_eq!(
        harness.document().kept_focus_within(first_window),
        held_notes,
        "the first window still holds its focus at the field it had"
    );

    // And back: the first window's field has it again, and the second keeps its own.
    focus(&mut harness, two, false);
    focus(&mut harness, one, true);
    assert!(
        harness.document().focus_is_within(notes),
        "the first window's field has the focus again"
    );
    let second_window = harness.find("two");
    assert_eq!(
        harness.document().kept_focus_within(second_window),
        held_search,
        "the second window keeps the field it had"
    );
}
