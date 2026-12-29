use super::*;
use crate::primitives::Canvas;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout};
use std::cell::Cell;
use std::rc::Rc;

/// The page was shown before the tab beside it. Carried from there over the side of another pane, on to
/// its middle, and frame by frame on the way, it keeps the size it was last seen at.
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
                                    let arrangement = CanvasArrangement::new(move |_size| {
                                        counted.set(counted.get() + 1); eprintln!("DBG {:?}", _size);
                                        Vec::new()
                                    });
                                    view! {
                                        <Canvas @test_id="content.2" arrangement={Some(arrangement)} />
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
    let press = |docks: &mut Docks, title: &str| {
        let tab = dock_tab(docks.harness.document(), root, title);
        docks.harness.click(docks.harness.center(tab));
        docks.harness.settle();
    };
    press(&mut docks, "Tab 2");
    let size = docks.content(2).size();
    press(&mut docks, "Tab 1");
    let left = docks.content(1);
    assert_eq!(left.size(), size);
    let before = laid.get();
    docks.carry();
    eprintln!("DBG lifted");
    docks.over(left.center());
    eprintln!("DBG over own");
    docks.over(in_from(left, Side::Right, DEEP));
    eprintln!("DBG side");
    assert_eq!(docks.content(2).size(), size);
    assert_eq!(laid.get(), before, "not laid out anew");
}
