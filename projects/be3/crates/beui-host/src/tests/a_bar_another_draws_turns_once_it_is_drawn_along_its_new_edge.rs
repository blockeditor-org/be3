use super::*;
use crate::Direction;
use crate::dock::use_dock_bar;
use crate::dock::{BarDrawn, DockAlign, DockBar, DockBarControl, DockBarPlacement, DockEdge};
use be_lib_ui_types::LATE_PICTURE;

thread_local! {
    static BAR: std::cell::Cell<Option<DockBarControl>> = const { std::cell::Cell::new(None) };
}

/// A bar whose body an app draws, which says how it is drawn when the test does.
#[component]
fn AppBar() -> NodeId {
    let control = use_dock_bar();
    BAR.set(control);
    let upright = move || control.is_some_and(|control| control.direction() == Direction::Vertical);
    let points = |points: f32| Length::Size(Size::Custom(points));
    let sides = create_memo(move || match upright() {
        true => (points(24.0), points(120.0)),
        false => (points(120.0), points(24.0)),
    });
    view! {
        <Frame @test_id="bar" width={move || sides.get().0} height={move || sides.get().1} />
    }
}

#[test]
fn a_bar_another_draws_turns_once_it_is_drawn_along_its_new_edge() {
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
                    <DockBar id=9 parent=FILES placement={at(DockEdge::Bottom)}>
                        <AppBar />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let control = BAR.get().expect("the bar's body is built");
    let bar = |harness: &Harness| harness.rect(harness.find("bar"));
    control.body_drawn(Some(BarDrawn::Along(Direction::Horizontal)));
    harness.settle();
    let below = bar(&harness);

    // Put at an edge it lies along the other way, it shows as it did until it is drawn so.
    control.place(at(DockEdge::Left));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(bar(&harness), below);
    control.body_drawn(Some(BarDrawn::Along(Direction::Vertical)));
    harness.settle();
    let left = bar(&harness);
    assert!(left.height() > left.width(), "{left:?}");

    // At one it lies along the same way it goes at once.
    control.place(at(DockEdge::Right));
    harness.settle();
    let right = bar(&harness);
    assert!(right.left() > left.right(), "{right:?}");

    // One drawn too late goes where it is put with what it has.
    control.place(at(DockEdge::Bottom));
    harness.frame(Vec::new());
    assert_eq!(bar(&harness), right);
    harness.pause(LATE_PICTURE);
    harness.settle();
    assert_eq!(bar(&harness), below);
}
