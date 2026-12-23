use super::*;
use crate::WindowHandle;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

#[test]
fn a_window_of_only_a_tool_pill_takes_the_keyboard_and_focuses_nothing() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <styled::TextInput @test_id="main" value="" label="Main" />
                <Window id={window} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <ToolPill>||
                        <Button @test_id="bold" label="Bold" />
                    </ToolPill>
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
        "a press on a bar in a window of its own focuses nothing in it"
    );
}
