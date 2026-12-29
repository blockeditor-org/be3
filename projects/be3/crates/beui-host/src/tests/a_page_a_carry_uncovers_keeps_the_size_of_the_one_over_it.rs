use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout};
use crate::primitives::Canvas;
use std::cell::Cell;
use std::rc::Rc;

/// The pane has another size since the page was last shown in it. The tab over the page is carried to
/// the side of their pane and on to another: the page has the size that one had, at both.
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
    for title in ["Tab 2", "Tab 1"] {
        let tab = dock_tab(docks.harness.document(), root, title);
        docks.harness.click(docks.harness.center(tab));
        docks.harness.settle();
    }
    let splitter = docks
        .harness
        .center(docks.harness.find("dock.splitter.split"));
    docks.harness.drag(splitter, splitter + vec2(60.0, 0.0));
    docks.harness.settle();
    let page = docks.content(1);
    let right = docks.content(3);

    let before = laid.get();
    docks.carry_tab("Tab 1");
    docks.over(in_from(page, Side::Right, DEEP));
    assert_eq!(docks.content(2).size(), page.size());
    docks.over(right.center());
    assert_eq!(docks.content(2).size(), page.size(), "over another pane");
    assert!(
        laid.get() <= before + 2,
        "as each place uncovers it: {}",
        laid.get() - before
    );
}
