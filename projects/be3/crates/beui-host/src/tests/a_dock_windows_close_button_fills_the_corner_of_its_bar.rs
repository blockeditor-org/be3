use super::*;
use crate::dock::{DockPane, DockTab, DockWindow, DockWindowOpening, DockingLayout};
use crate::dock_host::unstyled::DockApi;
use crate::geometry::vec2;

#[test]
fn a_dock_windows_close_button_fills_the_corner_of_its_bar() {
    let _root = crate::reactive::RootScope::new();
    let dock = NodeRef::new();
    let open = create_signal(true);
    let placed = Rect::from_min_size(pos2(80.0, 60.0), vec2(320.0, 220.0));
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <DockPane id="main">
                        <DockTab id=1u64 title="Tab 1">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockWindow id="window" opens={DockWindowOpening::At(placed)}>
                        <DockPane id="floating">
                            <Show value={open}>
                                <DockTab id=2u64 title="Tab 2" on_close={move || open.set(false)}>
                                    <Frame />
                                </DockTab>
                            </Show>
                        </DockPane>
                    </DockWindow>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let shown = |harness: &Harness| {
        let state = harness.document().api::<DockApi>(dock.get()).state();
        state
            .windows()
            .first()
            .and_then(|window| state.window_rect(*window))
    };

    // Beside the glyph, clear of the edges a window is resized by.
    let margin = pos2(placed.right() - 9.0, placed.top() + 9.0);
    harness.drag(margin, margin + vec2(-60.0, 40.0));
    harness.frame(Vec::new());
    assert_eq!(
        shown(&harness),
        Some(placed),
        "a drag from there moves nothing"
    );

    harness.click(margin);
    harness.frame(Vec::new());
    assert_eq!(shown(&harness), None, "a click there closes the window");
}
