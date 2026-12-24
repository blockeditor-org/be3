use super::*;
use crate::dock::{DockTabControl, use_dock_tab};
use crate::dock_host::unstyled::DockApi;
use crate::reactive::*;

type Control = StoredCell<Option<DockTabControl>>;

#[component]
fn Program(control: Control) -> NodeId {
    control.set(use_dock_tab());
    view! {
        <Frame @test_id="program" width=200.0 height=120.0 />
    }
}

#[test]
fn content_that_asks_for_its_tabs_menu_opens_it_there_and_hides_its_window() {
    let _root = crate::reactive::RootScope::new();
    let dock = NodeRef::new();
    let control: Control = StoredCell::new(None);
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="desktop">
                        <dock::DockTab id=1u64 title="Docked">
                            <Frame />
                        </dock::DockTab>
                    </dock::DockPane>
                    <dock::DockWindow
                        id="window"
                        opens={dock::DockWindowOpening::At(Rect::from_min_size(pos2(100.0, 80.0), vec2(360.0, 240.0)))}
                    >
                        <dock::DockPane id="program">
                            <dock::DockTab id=2u64 title="Floating">
                                <Program control />
                            </dock::DockTab>
                        </dock::DockPane>
                    </dock::DockWindow>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let dock = dock.get();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    for _ in 0..3 {
        harness.frame(Vec::new());
    }
    let control = control.get().expect("the program is in a tab");
    let at = harness.rect(harness.find("program")).min + vec2(40.0, 12.0);
    control.open_menu(at);
    for _ in 0..3 {
        harness.frame(Vec::new());
    }
    let item = harness.rect(harness.find("dock.tab.pop-out"));
    assert!(
        (item.min - at).length() < 12.0,
        "the menu opens at the point asked, {item:?} for {at:?}"
    );

    let hidden = |harness: &mut Harness| {
        let state = harness.document().api::<DockApi>(dock).state();
        state.is_hidden(state.windows()[0])
    };
    assert!(!hidden(&mut harness));
    control.hide_window();
    harness.frame(Vec::new());
    assert!(hidden(&mut harness), "the window its tab is in is hidden");
    control.show();
    harness.frame(Vec::new());
    assert!(!hidden(&mut harness), "and comes back as the tab is shown");
}
