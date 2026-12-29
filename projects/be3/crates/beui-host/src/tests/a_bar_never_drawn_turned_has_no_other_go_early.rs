use super::*;
use crate::Direction;
use crate::dock::use_dock_bar;
use crate::dock::{BarDrawn, DockAlign, DockBar, DockBarControl, DockBarPlacement, DockEdge};
use be_lib_ui_types::LATE_PICTURE;

thread_local! {
    static BARS: std::cell::Cell<[Option<DockBarControl>; 2]> = const { std::cell::Cell::new([None; 2]) };
}

/// A bar whose body an app draws, which says how it is drawn when the test does.
#[component]
fn AppBar(at: usize) -> NodeId {
    let mut bars = BARS.get();
    bars[at] = use_dock_bar();
    BARS.set(bars);
    let id = ["stuck", "bar"][at];
    view! {
        <Frame @test_id={id} width={Extent::px(60.0)} height={Extent::px(24.0)} />
    }
}

/// One bar's app goes on drawing it along the edge it left. It is waited for once, and another
/// that turns after is waited for all the same.
#[test]
fn a_bar_never_drawn_turned_has_no_other_go_early() {
    let _root = crate::reactive::RootScope::new();
    let at = |edge| DockBarPlacement::Over(edge, DockAlign::Center);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()} focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar id=8 parent=FILES placement={at(DockEdge::Top)}>
                        <AppBar at=0 />
                    </DockBar>
                    <DockBar id=9 parent=FILES placement={at(DockEdge::Bottom)}>
                        <AppBar at=1 />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let [stuck, bar] = BARS.get().map(|bar| bar.expect("the bar's body is built"));
    for control in [stuck, bar] {
        control.body_drawn(Some(BarDrawn::Along(Direction::Horizontal)));
    }
    harness.settle();
    let rect = |harness: &Harness, id: &str| harness.rect(harness.find(id));
    let (above, below) = (rect(&harness, "stuck"), rect(&harness, "bar"));

    stuck.place(at(DockEdge::Right));
    harness.frame(Vec::new());
    assert_eq!(rect(&harness, "stuck"), above);
    harness.pause(LATE_PICTURE);
    harness.settle();
    let right = rect(&harness, "stuck");
    assert_ne!(right, above, "it is waited for no longer");

    bar.place(at(DockEdge::Left));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(rect(&harness, "bar"), below, "it is yet to be drawn turned");
    assert_eq!(rect(&harness, "stuck"), right);
    bar.body_drawn(Some(BarDrawn::Along(Direction::Vertical)));
    harness.settle();
    assert_ne!(rect(&harness, "bar"), below);
}
