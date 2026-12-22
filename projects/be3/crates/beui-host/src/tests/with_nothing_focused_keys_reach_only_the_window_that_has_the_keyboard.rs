use super::*;
use crate::WindowHandle;
use crate::reactive::*;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

/// What stands in for an app's view: a bar that leaves the focus alone, and R scoped to it.
#[component]
fn Tools(name: &'static str, hits: Signal<Vec<&'static str>>) -> NodeId {
    let node = NodeRef::new();
    action_scope(&node);
    Action::new(format!("{name}.rectangle"), "Rectangle", move || {
        hits.update(|hits| hits.push(name))
    })
    .shortcut(Chord::key(Key::R))
    .register();
    view! {
        <List @node_ref=&node spacing=0.0>
            <ToolPill>
                <Button @test_id={name} label={name} />
            </ToolPill>
        </List>
    }
}

#[test]
fn with_nothing_focused_keys_reach_only_the_window_that_has_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let hits = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window id={one} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <Tools name="one" hits />
                </Window>
                <Window id={two} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <Tools name="two" hits />
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window: two,
        focused: true,
    });
    harness.frame(Vec::new());
    assert_eq!(harness.document().focused_node(), None);

    harness.key(Key::R, Modifiers::NONE);
    assert_eq!(hits.get_untracked(), vec!["two"]);

    harness.key(Key::Tab, Modifiers::NONE);
    let button = harness.find("two");
    assert!(
        harness.document().focus_is_within(button),
        "Tab goes to the first stop of the window that has the keyboard"
    );
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(
        harness.document().focus_is_within(button),
        "and past its last comes round to it, not into the other window"
    );
}
