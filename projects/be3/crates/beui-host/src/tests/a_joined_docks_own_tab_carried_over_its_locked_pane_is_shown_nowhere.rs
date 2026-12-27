use super::*;

/// The dock joined in tab 1 has tabs 2 and 4 in one pane and 3 in another, which is locked.
#[test]
fn a_joined_docks_own_tab_carried_over_its_locked_pane_is_shown_nowhere() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let outer = DockingLayout::<u64>::new();
        let inner = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout=outer>
                    <DockPane id="main">
                        <DockTab id=1u64 title="Nested">
                            <dock::Docking layout=inner>
                                <DockSplit id="inside">
                                    <DockPane id="free" active=2u64>
                                        {numbered(2)}
                                        {numbered(4)}
                                    </DockPane>
                                    <DockPane id="locked" locked=true>{numbered(3)}</DockPane>
                                </DockSplit>
                            </dock::Docking>
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let root = harness.document().root().expect("the dock was built");
    let mut docks = Docks { harness, root };
    let (own, locked) = (docks.content(2), docks.content(3));
    let titles = docks.titles();
    docks.carry();
    for at in [locked.center(), own.center()] {
        docks.over(at);
        let shown = docks.harness.document().find_test_id("dock.drop");
        assert!(shown.is_none(), "neither pane takes it, at {at:?}");
        assert_eq!(docks.content(3), locked);
    }
    docks.over(locked.center());
    docks.harness.up(locked.center(), PointerButton::Primary);
    docks.harness.frames_to_settle();
    assert_eq!(docks.titles(), titles);
}
