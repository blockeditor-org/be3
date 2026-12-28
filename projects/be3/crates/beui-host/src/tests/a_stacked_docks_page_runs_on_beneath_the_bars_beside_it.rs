use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};

/// Where a dock shows one tab at a time a bar beside its tab floats over the page, which reaches the
/// window's edges beneath it, and what the page scrolls rests clear of it.
#[test]
fn a_stacked_docks_page_runs_on_beneath_the_bars_beside_it() {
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
    for at in DockEdge::ALL {
        layout.place_bar(&9, DockBarPlacement::Beside(at, DockAlign::Start));
        harness.settle();
        let stack = harness.rect(harness.find("dock.stack"));
        let scroll = harness.rect(harness.find("scroll"));
        assert_eq!(scroll, Rect::from_min_size(Pos2::ZERO, VIEWPORT), "{at:?}");
        let tool = harness.rect(harness.find("bar.9"));
        assert!(tool.min.y > stack.max.y, "{tool:?} is clear of {stack:?}");
        let rows = harness.rect(harness.find("rows"));
        match at {
            DockEdge::Top => assert!(rows.min.y > tool.max.y),
            DockEdge::Left => assert!(rows.min.x > tool.max.x),
            DockEdge::Right => assert!(rows.max.x < tool.min.x),
            DockEdge::Bottom => {
                let end = VIEWPORT.y - tool.max.y;
                assert_eq!(end, 8.0, "{tool:?} floats");
                harness.scroll(scroll.center(), vec2(0.0, 5000.0));
                harness.settle();
                let rows = harness.rect(harness.find("rows"));
                assert!(rows.max.y < tool.min.y, "{rows:?} ends clear of {tool:?}");
                harness.scroll(scroll.center(), vec2(0.0, -5000.0));
                harness.settle();
            }
        }
    }
}
