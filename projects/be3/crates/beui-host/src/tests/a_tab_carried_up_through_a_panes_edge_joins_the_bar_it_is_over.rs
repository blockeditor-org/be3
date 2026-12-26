use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout, Entry, SplitSize};

/// Under a pane's top edge the tab parts it, which takes its bar from there: carried on up to where
/// the bar was, the tab joins it rather than the one beside it that did not move.
#[test]
fn a_tab_carried_up_through_a_panes_edge_joins_the_bar_it_is_over() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <Docking layout focus=30u64>
                    <DockSplit id="outer" size={SplitSize::Fraction(0.24)}>
                        <DockPane id="files">
                            <DockTab id=1u64 title="Files">
                                <Frame />
                            </DockTab>
                            <DockTab id=2u64 title="Settings">
                                <Frame />
                            </DockTab>
                            <DockTab id=3u64 title="History">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockSplit id="inner" size={SplitSize::Fraction(0.5)}>
                            <DockPane id="editors">
                                <DockTab id=20u64 title="Small text">
                                    <Frame />
                                </DockTab>
                                <DockTab id=21u64 title="Large canvas">
                                    <Frame />
                                </DockTab>
                            </DockPane>
                            <DockPane id="right">
                                <DockTab id=30u64 title="Large text">
                                    <Frame />
                                </DockTab>
                            </DockPane>
                        </DockSplit>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, vec2(1100.0, 720.0));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let root = harness.document().root().expect("the dock was built");
    let pane_of = |id: u64| {
        let tab = layout.tab_of(&id).expect("the tab is declared");
        let state = layout.state().get_untracked();
        state
            .locate(Entry::Tab(tab))
            .expect("the tab is in a pane")
            .0
    };
    let tab =
        |harness: &Harness, title: &str| harness.center(dock_tab(harness.document(), root, title));
    let (carried, onto) = (tab(&harness, "Large text"), tab(&harness, "Small text"));
    let corners = [carried, carried + vec2(0.0, 60.0), pos2(600.0, 300.0), onto];

    harness.down(carried, PointerButton::Primary);
    for ends in corners.windows(2) {
        for step in 1..=30 {
            harness.hover(ends[0] + (ends[1] - ends[0]) * (step as f32 / 30.0));
        }
    }
    harness.up(onto, PointerButton::Primary);
    harness.frames_to_settle();

    assert_eq!(pane_of(30), pane_of(20));
}
