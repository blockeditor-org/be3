use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::app::{AccessibilityRequest, App, Setup};
use be_lib_window_system::platform::{PlatformHandle, Surface};
use be_lib_window_system::top_level::TopLevels;

/// A platform that opens every window it is asked for, and keeps what it is told of each.
struct Phone {
    raised: Signal<Vec<WindowId>>,
    described: Signal<Vec<(WindowId, Vec<String>)>>,
}

impl PlatformHandle for Phone {
    fn surface(&self, _window: WindowId) -> Option<Surface> {
        Some(Surface::Offscreen {
            width: 300,
            height: 200,
        })
    }

    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        Some((300, 200))
    }

    fn raise_window(&mut self, window: WindowId) {
        self.raised.update(|raised| raised.push(window));
    }

    fn publish_accessibility(
        &mut self,
        window: WindowId,
        tree: &mut dyn FnMut() -> accesskit::TreeUpdate,
    ) {
        let labels = tree().nodes.into_iter();
        let labels =
            labels.filter_map(|(_, node)| node.label().or(node.value()).map(str::to_owned));
        let labels = labels.filter(|label| label.starts_with("In "));
        let labels: Vec<_> = labels.collect();
        if !labels.is_empty() {
            self.described
                .update(|described| described.push((window, labels)));
        }
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(TopLevels);
    }
}

/// A screen reader listening to one window is told of that one alone, and a window is brought
/// before the person by itself.
#[test]
fn each_top_level_window_is_raised_and_described_by_itself() {
    let _root = RootScope::new();
    let window = WindowId::next();
    let layer = NodeRef::new();
    let raise = create_signal(0);
    let counted = create_signal(0);
    let document = build_node(move || {
        let top_level = top_level_placement();
        create_effect(move || {
            if raise.get() > 0 {
                layer.get().raise_overlay();
            }
        });
        view! {
            <List spacing=0.0>
                <Text>"In the main window"</Text>
                <Window
                    @node_ref=&layer
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|_: WindowHandle|
                    <Text>{create_memo(move || format!("In the other, {}", counted.get()))}</Text>
                </Window>
            </List>
        }
    });
    let (raised, described) = (create_signal(Vec::new()), create_signal(Vec::new()));
    let mut stepped = Stepped::on(
        context(),
        Showing(document),
        vec2(300.0, 200.0),
        Phone { raised, described },
    );
    let settle = |stepped: &mut Stepped| {
        for _ in 0..3 {
            stepped.frame(Vec::new());
        }
        described.update(std::mem::take)
    };
    assert_eq!(settle(&mut stepped), []);
    let listen = |stepped: &mut Stepped, window, request| {
        App::accessibility(stepped.runner(), window, request);
    };

    listen(&mut stepped, window, AccessibilityRequest::InitialTree);
    let told = |text: &str| (window, vec![text.to_owned()]);
    assert_eq!(settle(&mut stepped), [told("In the other, 0")]);
    counted.set(1);
    assert_eq!(settle(&mut stepped), [told("In the other, 1")]);

    listen(&mut stepped, window, AccessibilityRequest::Deactivated);
    listen(
        &mut stepped,
        WindowId::MAIN,
        AccessibilityRequest::InitialTree,
    );
    counted.set(2);
    assert_eq!(
        settle(&mut stepped),
        [(WindowId::MAIN, vec!["In the main window".to_owned()])]
    );

    raise.set(1);
    settle(&mut stepped);
    assert_eq!(raised.get_untracked(), [window]);
}
