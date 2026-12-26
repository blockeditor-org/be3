use super::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowReport};

/// What stands in for an editor: a frame that registers Undo and hears Escape in its window, and
/// a page in a window beside it.
#[component]
fn Editor(name: &'static str, group: u64, page: WindowId, hits: Signal<Vec<String>>) -> NodeId {
    view! {
        <List spacing=0.0>
            <Window group={Some(group)} size={vec2(300.0, 40.0)}>|_: WindowHandle| {
                Action::new(format!("{name}.undo"), "Undo", move || {
                    hits.update(|hits| hits.push(format!("{name} undo")))
                })
                .shortcut(Chord::ctrl(Key::Z))
                .register();
                on_key(KeyAt::Window, KeyPhase::Bubble, KeyReveal::Focus, move |event| {
                    let escape = event
                        .press()
                        .is_some_and(|press| press.pressed && press.key == Key::Escape);
                    if escape {
                        hits.update(|hits| hits.push(format!("{name} escape")));
                    }
                    escape
                });
                view! {
                    <Text>"Frame"</Text>
                }
            }</Window>
            <Window id={page} group={Some(group)} size={vec2(300.0, 120.0)}>|_: WindowHandle|
                <Text>"Page"</Text>
            </Window>
        </List>
    }
}

#[test]
fn a_key_in_a_window_of_a_view_reaches_what_another_of_its_windows_registered() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let hits = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Editor name="one" group=1 page={one} hits />
                <Editor name="two" group=2 page={two} hits />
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

    harness.key(Key::Z, Modifiers::CTRL);
    harness.key(Key::Escape, Modifiers::NONE);

    assert_eq!(hits.get_untracked(), ["two undo", "two escape"]);
}
