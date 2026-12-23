use super::*;
use crate::WindowHandle;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

#[test]
fn a_window_with_a_bar_over_a_field_leaves_the_field_alone() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window id={window} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <List spacing=0.0>
                        <ToolPill>||
                            <Button @test_id="bold" label="Bold" />
                        </ToolPill>
                        <styled::TextInput @test_id="body" value="" label="Body" />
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
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().input().focused(),
        None,
        "a field nobody asked to type in opens no on-screen keyboard"
    );

    let (bold, body) = (harness.find("bold"), harness.find("body"));
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(harness.document().focus_is_within(bold));
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(harness.document().focus_is_within(body));
}
