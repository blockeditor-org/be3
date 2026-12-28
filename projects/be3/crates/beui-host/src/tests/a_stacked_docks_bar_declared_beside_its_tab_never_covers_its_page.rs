use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};

/// Where a dock shows one tab at a time a bar beside its tab looks as one over it does. One declared
/// beside it leaves the page's end clear wherever it goes: placed over it while the dock was tiled,
/// or dropped far in from the edge.
#[test]
fn a_stacked_docks_bar_declared_beside_its_tab_never_covers_its_page() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <styled::Scroll @test_id={"scroll"}>
                                <Frame height=2000.0 @test_id={"rows"} />
                            </styled::Scroll>
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9
                        parent=FILES
                        placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start)}
                    >
                        <TestToolBar />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    layout.place_bar(&9, DockBarPlacement::Over(DockEdge::Left, DockAlign::Start));
    harness.settle();
    let clear = |harness: &Harness| {
        let rows = harness.rect(harness.find("rows"));
        (rows, harness.rect(harness.find("bar.9")))
    };
    let (rows, bar) = clear(&harness);
    assert!(rows.min.x > bar.max.x, "{rows:?} is clear of {bar:?}");

    for (edge, to) in [
        (DockEdge::Right, pos2(VIEWPORT.x * 0.8, VIEWPORT.y * 0.5)),
        (DockEdge::Left, pos2(VIEWPORT.x * 0.2, VIEWPORT.y * 0.5)),
    ] {
        let grip = grip_of(&harness, "bar.9");
        harness.drag_and_rest(grip, to);
        harness.settle();
        let placed = layout.bar_placement(&9);
        assert!(
            placed.is_some_and(|placed| placed.is_beside() && placed.edge() == edge),
            "{placed:?} at {edge:?}"
        );
        let (rows, bar) = clear(&harness);
        match edge {
            DockEdge::Right => assert!(rows.max.x < bar.min.x, "{rows:?} is clear of {bar:?}"),
            _ => assert!(rows.min.x > bar.max.x, "{rows:?} is clear of {bar:?}"),
        }
    }
}
