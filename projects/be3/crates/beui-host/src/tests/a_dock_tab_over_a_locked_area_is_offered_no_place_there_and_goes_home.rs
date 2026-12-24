use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout, SplitSize};

fn shown(harness: &Harness, test_id: &str) -> bool {
    harness
        .document()
        .find_test_id(test_id)
        .and_then(|node| harness.document().node_rect(node))
        .is_some_and(|rect| rect.width() > 0.0 && rect.height() > 0.0)
}

#[test]
fn a_dock_tab_over_a_locked_area_is_offered_no_place_there_and_goes_home() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=10u64>
                    <DockSplit id="workspace" size={SplitSize::Fraction(0.3)}>
                        <DockPane id="files" locked=true>
                            <DockTab id=1u64 title="Tab 1">
                                <Frame />
                            </DockTab>
                            <DockTab id=2u64 title="Tab 2">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="editors">
                            <DockTab id=10u64 title="Tab 10">
                                <Frame />
                            </DockTab>
                            <DockTab id=11u64 title="Tab 11">
                                <Frame />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let root = harness.document().root().expect("the dock was built");
    let tab = |harness: &Harness, title: &str| {
        harness.center(dock_tab(harness.document(), root, title))
    };
    let (home, over, beside) = (
        tab(&harness, "Tab 10"),
        tab(&harness, "Tab 1"),
        tab(&harness, "Tab 2"),
    );

    harness.down(home, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(over)]);
    harness.frames_to_settle();
    assert!(shown(&harness, "dock.preview"), "the tab is carried");
    assert!(
        !shown(&harness, "dock.drop"),
        "a tab over a locked area's bar is shown no place to land"
    );
    assert_eq!(
        tab(&harness, "Tab 2"),
        beside,
        "and that bar opens no gap for it"
    );

    harness.up(over, PointerButton::Primary);
    harness.frames_to_settle();
    assert_eq!(tab(&harness, "Tab 10"), home, "let go there, it goes home");
}
