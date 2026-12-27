use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout, Entry, SplitSize};

/// The bar beside it ends nearer to where the tab is drawn than the tab's places in its own do.
#[test]
fn a_tab_carried_along_its_bar_stays_in_it_past_the_end_of_the_one_beside_it() {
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
                            <DockTab id=2u64 title="Settings of the files">
                                <Frame />
                            </DockTab>
                            <DockTab id=3u64 title="History">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="editors">
                            <DockTab id=30u64 title="Large text of the user">
                                <Frame />
                            </DockTab>
                            <DockTab id=20u64 title="Small text of the user">
                                <Frame />
                            </DockTab>
                            <DockTab id=21u64 title="Large canvas of the user">
                                <Frame />
                            </DockTab>
                        </DockPane>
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
    let names = [
        "Small text of the user",
        "Large canvas of the user",
        "Large text of the user",
    ];
    let [carried, right, left] = names.map(|title| tab(&harness, title));
    // Its start: its middle is into it.
    let left = left - vec2(70.0, 0.0);

    harness.touch(TouchPhase::Start, carried);
    let below = carried + vec2(0.0, 60.0);
    for ends in [(carried, below), (below, right), (right, left)] {
        let steps = ((ends.1 - ends.0).length() / 6.5).ceil();
        for step in 1..=steps as usize {
            let at = ends.0 + (ends.1 - ends.0) * (step as f32 / steps);
            harness.touch(TouchPhase::Move, at);
        }
    }
    harness.touch(TouchPhase::End, left);
    harness.frames_to_settle();

    assert_eq!(pane_of(20), pane_of(21), "it stays in its bar");
    let [moved, _, passed] = names.map(|title| tab(&harness, title));
    assert!(moved.x < passed.x, "in the place it was let go");
}
