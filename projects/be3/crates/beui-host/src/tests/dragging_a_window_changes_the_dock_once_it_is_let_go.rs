use super::*;
use crate::dock::DockingLayout;
use crate::dock_host::unstyled::DockApi;
use crate::reactive::*;

#[test]
fn dragging_a_window_changes_the_dock_once_it_is_let_go() {
    let _root = crate::reactive::RootScope::new();
    let dock = NodeRef::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="desktop" />
                    <dock::DockWindow
                        id="window"
                        opens={dock::DockWindowOpening::At(Rect::from_min_size(pos2(100.0, 80.0), vec2(360.0, 240.0)))}
                    >
                        <dock::DockPane id="program">
                            <dock::DockTab id=1u64 title="Program">
                                <Frame />
                            </dock::DockTab>
                        </dock::DockPane>
                    </dock::DockWindow>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let dock = dock.get();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let state = harness.document().api::<DockApi>(dock).state();
    let window = state.windows()[0];
    let before = state.window_rect(window).expect("the window is open");
    let tab = harness
        .document()
        .node_rect(dock_tab(harness.document(), dock, "Program"))
        .expect("the tab is laid out");
    let held = pos2(tab.max.x + 40.0, tab.center().y);
    let changes = Rc::new(std::cell::Cell::new(0));
    let counted = Rc::clone(&changes);
    create_effect(move || {
        layout.state().track();
        counted.set(counted.get() + 1);
    });

    harness.frame(vec![
        Input::PointerMoved(held),
        Input::PointerButton {
            pos: held,
            button: PointerButton::Primary,
            pressed: true,
        },
    ]);
    harness.frame(Vec::new());
    let settled = changes.get();
    harness.frame(
        (1..=8)
            .map(|step| Input::PointerMoved(held + vec2(10.0 * step as f32, 5.0 * step as f32)))
            .collect(),
    );
    let shown = harness
        .document()
        .node_rect(dock_tab(harness.document(), dock, "Program"));
    assert_eq!(
        shown.map(|shown| shown.min),
        Some(tab.min + vec2(80.0, 40.0)),
        "the window follows the pointer"
    );
    assert_eq!(
        changes.get() - settled,
        0,
        "and nothing that goes by the dock is woken by it"
    );
    harness.frame(vec![Input::PointerButton {
        pos: held + vec2(80.0, 40.0),
        button: PointerButton::Primary,
        pressed: false,
    }]);
    harness.frame(Vec::new());
    assert_eq!(changes.get() - settled, 1, "let go, it is told of once");
    let state = harness.document().api::<DockApi>(dock).state();
    assert_eq!(
        state.window_rect(window),
        Some(before.translate(vec2(80.0, 40.0))),
        "the window ends under the last move"
    );
}
