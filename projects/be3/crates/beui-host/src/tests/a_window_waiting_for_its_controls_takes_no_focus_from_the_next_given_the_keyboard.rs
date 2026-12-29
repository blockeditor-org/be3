use super::*;
use crate::WindowHandle;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

/// A page given the keyboard before it shows anything, and a picker opened over it whose field has
/// the focus as it opens.
#[test]
fn a_window_waiting_for_its_controls_takes_no_focus_from_the_next_given_the_keyboard() {
    for apart in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let (page, picker) = (WindowId::next(), WindowId::next());
        let document = build_node(move || {
            view! {
                <List spacing=0.0>
                    <Window id={page} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                        <List spacing=0.0 />
                    </Window>
                    <Window id={picker} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                        <List spacing=0.0>
                            <styled::TextInput @test_id="search" value="" label="Search" />
                        </List>
                    </Window>
                </List>
            }
        });
        let mut harness = Harness::hosting_windows(document, VIEWPORT);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let search = harness.find("search");
        harness.document_mut().focus_into(search);
        for (window, focused) in [(page, true), (page, false), (picker, true)] {
            harness.report_window(WindowReport::Focused { window, focused });
            if apart && focused {
                harness.frame(Vec::new());
            }
        }
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert!(
            harness.document().focus_is_within(search),
            "the page heard in a frame of its own: {apart}"
        );
    }
}
