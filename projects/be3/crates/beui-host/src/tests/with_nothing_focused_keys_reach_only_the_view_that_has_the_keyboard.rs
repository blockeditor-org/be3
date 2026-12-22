use super::*;
use crate::WindowHandle;
use crate::reactive::*;
use crate::styled::{Button, ToolPill};
use crate::unstyled::Window;
use crate::{WindowId, WindowReport};

/// What stands in for an editor: a control, a bar in a window of its own that leaves the focus
/// alone, and R scoped to it all.
#[component]
fn Tools(name: &'static str, bar: WindowId, hits: Signal<Vec<&'static str>>) -> NodeId {
    let node = NodeRef::new();
    action_scope(&node);
    Action::new(format!("{name}.rectangle"), "Rectangle", move || {
        hits.update(|hits| hits.push(name))
    })
    .shortcut(Chord::key(Key::R))
    .register();
    view! {
        <List @node_ref=&node spacing=0.0>
            <Button @test_id={format!("{name}.page")} label="Page" />
            <Window id={bar} size={vec2(200.0, 40.0)}>|_: WindowHandle|
                <ToolPill>
                    <Button @test_id={name} label={name} />
                </ToolPill>
            </Window>
        </List>
    }
}

#[test]
fn with_nothing_focused_keys_reach_only_the_view_that_has_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let (one_bar, two_bar) = (WindowId::next(), WindowId::next());
    let hits = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Window id={one} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <Tools name="one" bar={one_bar} hits />
                </Window>
                <Window id={two} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                    <Tools name="two" bar={two_bar} hits />
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    harness.report_window(WindowReport::Focused {
        window: two_bar,
        focused: true,
    });
    harness.frame(Vec::new());
    assert_eq!(harness.document().focused_node(), None);

    harness.key(Key::R, Modifiers::NONE);
    assert_eq!(hits.get_untracked(), vec!["two"]);

    harness.key(Key::Tab, Modifiers::NONE);
    let (page, tool) = (harness.find("two.page"), harness.find("two"));
    assert!(
        harness.document().focus_is_within(tool),
        "Tab goes to the first stop of the window that has the keyboard"
    );
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(
        harness.document().focus_is_within(page),
        "then through the rest of its view, not into the other"
    );
    harness.key(Key::Tab, Modifiers::NONE);
    assert!(harness.document().focus_is_within(tool));
}
