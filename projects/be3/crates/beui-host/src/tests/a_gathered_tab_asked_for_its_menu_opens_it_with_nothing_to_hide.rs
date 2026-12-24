use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockTabControl, SplitSize, use_dock_tab};
use crate::reactive::*;

#[component]
fn Inspector(held: StoredCell<Option<DockTabControl>>) -> NodeId {
    held.set(use_dock_tab());
    view! {
        <Frame @test_id="content.2" />
    }
}

/// A phone gathers the panes beside a locked one under it, each with its tabs alone.
#[test]
fn a_gathered_tab_asked_for_its_menu_opens_it_with_nothing_to_hide() {
    let _root = crate::reactive::RootScope::new();
    let held: StoredCell<Option<DockTabControl>> = StoredCell::new(None);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking focus=1u64>
                    <DockSplit id="root" size={SplitSize::Second(STAGED_SIDE_WIDTH)}>
                        <DockPane id="stage" locked=true bare=true>
                            <DockTab id=1u64 title="Stage">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="inspector">
                            <DockTab id=2u64 title="Inspector" may_hide=true on_close={|| {}}>
                                <Inspector held />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    assert!(harness.document().find_test_id("dock.compact").is_some());
    let control = held.get().expect("the tab's content is built");
    let at = harness.rect(harness.find("content.2")).center();
    control.open_menu(at);
    harness.settle();
    assert!(
        harness
            .document()
            .find_test_id("dock.tab.pop-out")
            .is_some()
    );
    assert!(
        harness.document().find_test_id("dock.tab.hide").is_none(),
        "it is in no window"
    );
}
