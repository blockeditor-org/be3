use super::*;
use crate::WindowHandle;
use crate::reactive::*;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

/// An editor's view given the keyboard while its content loads, and which then shows a bar with a
/// field in it, as the files pane does.
#[test]
fn a_window_whose_bar_and_field_load_after_it_has_the_keyboard_leaves_the_field_alone() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let loaded = create_signal(false);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window id={window} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <List spacing=0.0>
                        <Show value={loaded}>
                            <List spacing=0.0>
                                <ToolPill>||
                                    <styled::TextInput @test_id="filter" value="" label="Filter" />
                                </ToolPill>
                                <Button @test_id="row" label="Row" />
                            </List>
                        </Show>
                    </List>
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window,
        focused: true,
    });
    loaded.set(true);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().input().focused(),
        None,
        "a field nobody asked to type in opens no on-screen keyboard"
    );

    let filter = harness.find("filter");
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(harness.document().focus_is_within(filter));
}
