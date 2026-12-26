use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockWindow, DockWindowOpening, DockingLayout};
use crate::{Rect, vec2};

#[test]
fn the_dock_switcher_shows_the_recent_tabs_and_a_pick_shows_one() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = crate::dock_host::styled::DockHostLayout::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost layout=host>
                <dock::Docking layout={layout}>
                    <DockSplit id="split">
                        <DockPane id="left">
                            <DockTab id=1u64 title="One">
                                <Frame />
                            </DockTab>
                            <DockTab id=2u64 title="Two">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="right">
                            <DockTab id=3u64 title="Three">
                                <Frame />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                    <DockWindow
                        id="window"
                        opens={DockWindowOpening::At(Rect::from_min_size(pos2(40.0, 40.0), vec2(200.0, 150.0)))}
                    >
                        <DockPane id="window">
                            <DockTab id=4u64 title="Four">
                                <Frame />
                            </DockTab>
                        </DockPane>
                    </DockWindow>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    for tab in [2, 4, 3, 1] {
        layout.show(&tab);
    }
    harness.frame(Vec::new());
    assert!(
        harness.document().find_test_id("dock.switch.1").is_none(),
        "the switcher is closed until a switch begins"
    );

    host.begin_switch(false);
    host.step_switch(false);
    harness.frame(Vec::new());
    for tab in 1..=4 {
        assert!(
            harness
                .document()
                .find_test_id(&format!("dock.switch.{tab}"))
                .is_some(),
            "the switcher lists tab {tab}, whichever pane or window it is in"
        );
    }
    let chosen = host
        .state()
        .with(|state| state.switch().map(|switch| switch.chosen));
    assert_eq!(chosen, Some(crate::dock::TabId::new(4)));
    assert_eq!(layout.focused(), Some(1), "switching shows nothing yet");

    host.cancel_switch();
    harness.frame(Vec::new());
    assert!(harness.document().find_test_id("dock.switch.1").is_none());
    assert_eq!(layout.focused(), Some(1), "cancelling leaves the tab shown");

    host.begin_switch(true);
    harness.frame(Vec::new());
    harness.click(harness.center(harness.find("dock.switch.4")));
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(4), "picking a row shows its tab");
    assert!(!host.switching(), "and ends the switch");

    host.hide_window(crate::dock::TabId::new(4));
    host.begin_switch(false);
    harness.frame(Vec::new());
    harness.click(harness.center(harness.find("dock.switch.4")));
    harness.frame(Vec::new());
    assert_eq!(layout.focused(), Some(4), "a hidden window's shows it");
}
