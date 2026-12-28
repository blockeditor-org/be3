use super::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowReport};

/// What stands in for an editor: a frame that takes Ctrl+K ahead of what it places.
#[component]
fn Editor(name: &'static str, group: u64, frame: WindowId, hits: Signal<Vec<String>>) -> NodeId {
    view! {
        <Window id={frame} group={Some(group)} size={vec2(300.0, 40.0)}>|_: WindowHandle| {
            Action::new(format!("{name}.open"), "Open", move || {
                hits.update(|hits| hits.push(format!("{name} open")))
            })
            .shortcut(Chord::ctrl(Key::K))
            .at(KeyAt::Window)
            .capture()
            .register();
            view! {
                <Text>"Frame"</Text>
            }
        }</Window>
    }
}

/// The host says which editor it took the key for, which need not be the one last focused.
#[test]
fn a_key_intercepted_for_a_window_runs_the_action_of_its_view() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let hits = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Editor name="one" group=1 frame={one} hits />
                <Editor name="two" group=2 frame={two} hits />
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

    for window in [one, two] {
        harness.frame_in(
            window,
            vec![
                Input::Modifiers(Modifiers::CTRL),
                Input::InterceptedKey {
                    key: Key::K,
                    pressed: true,
                    repeat: false,
                },
            ],
        );
    }

    assert_eq!(hits.get_untracked(), ["one open", "two open"]);
}
