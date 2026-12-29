use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout};
use crate::primitives::Canvas;
use std::cell::Cell;
use std::rc::Rc;

/// The page is shown until the tab beside it is lifted. Uncovered by that one's drop place at the side
/// of their pane, it keeps the size it had there.
#[test]
fn a_page_a_carry_uncovers_keeps_the_size_of_the_one_over_it() {
    let _root = crate::reactive::RootScope::new();
    let laid = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&laid);
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <DockSplit id="split">
                        <DockPane id="left">
                            {numbered(1)}
                            <DockTab
                                id=2u64
                                title="Tab 2"
                                content={move || {
                                    let counted = Rc::clone(&counted);
                                    let arrangement = CanvasArrangement::new(move |_| {
                                        counted.set(counted.get() + 1);
                                        Vec::new()
                                    });
                                    view! {
                                        <Canvas
                                            @test_id="content.2"
                                            arrangement={Some(arrangement)}
                                        />
                                    }
                                }}
                            />
                        </DockPane>
                        <DockPane id="right">{numbered(3)}</DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let root = harness.document().root().expect("the dock was built");
    let mut docks = Docks { harness, root };
    let tab = dock_tab(docks.harness.document(), root, "Tab 2");
    docks.harness.click(docks.harness.center(tab));
    docks.harness.settle();
    let page = docks.content(2);

    // Pressed, Tab 1 is shown as it is lifted.
    let before = laid.get();
    docks.carry();
    docks.over(page.center());
    docks.over(in_from(page, Side::Right, DEEP));
    assert_eq!(docks.content(2).size(), page.size());
    assert!(
        laid.get() <= before + 1,
        "as it is uncovered: {}",
        laid.get() - before
    );
}
