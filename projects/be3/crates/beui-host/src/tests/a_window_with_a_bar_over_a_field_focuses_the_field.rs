use super::*;
use crate::WindowHandle;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

#[test]
fn a_window_with_a_bar_over_a_field_focuses_the_field() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window id={window} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <List spacing=0.0>
                        <ToolPill>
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
    let body = harness.find("body");
    assert!(harness.document().focus_is_within(body));
}
