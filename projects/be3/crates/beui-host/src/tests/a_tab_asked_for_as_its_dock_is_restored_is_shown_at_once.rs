use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};

fn dock(host: NodeRef, layout: DockingLayout<u64>, tabs: Signal<Vec<u64>>) -> Document {
    build_node(move || {
        view! {
            <dock_host::styled::DockHost @node_ref=&host>
                <dock::Docking layout>
                    <DockPane id="tabs">
                        <ForEach value={tabs}>|tab: u64|
                            <DockTab id={tab} title={format!("Tab {tab}")}>
                                <Frame />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    })
}

#[test]
fn a_tab_asked_for_as_its_dock_is_restored_is_shown_at_once() {
    let _root = crate::reactive::RootScope::new();
    let host = NodeRef::new();
    let layout = DockingLayout::new();
    let tabs = create_signal(vec![1, 2]);
    let mut harness = Harness::sized(dock(host.clone(), layout, tabs), WIDE_VIEWPORT);
    harness.frame(Vec::new());
    layout.show(&1);
    harness.frame(Vec::new());
    let saved = layout.snapshot();

    // The tabs declared stay the same, so nothing is declared anew.
    layout.restore(saved);
    layout.show(&2);
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(2));

    // Asked for before it is declared, and the person has gone to another tab since.
    layout.show(&9);
    harness.frame(Vec::new());
    let first = harness.center(dock_tab(harness.document(), host.get(), "Tab 1"));
    harness.click(first);
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(1));
    tabs.set(vec![1, 2, 9, 10]);
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(10), "9 was asked for before that");

    layout.show(&3);
    harness.frame(Vec::new());
    tabs.set(vec![1, 2, 9, 10, 3, 4]);
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(3), "nobody went elsewhere");
}
