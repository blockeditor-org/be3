use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use dock::styled::{DockBarGrip, DockBarSurface};

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

#[component]
fn LongBar() -> NodeId {
    let tools = create_signal((0..20u64).collect::<Vec<_>>());
    view! {
        <DockBarSurface label="Tools" @test_id="bar">||
            <Frame @test_id="grip">
                <DockBarGrip />
            </Frame>
            <ForEach value={tools}>|tool: u64|
                <styled::Button
                    @test_id={format!("tool.{tool}")}
                    icon_only=true
                    glyph={crate::icons::ICON_X}
                    label="Tool"
                />
            </ForEach>
        </DockBarSurface>
    }
}

/// Near an edge, a bar carried by its grip lies along it, as long and where it is once let go there,
/// and moves only as that place changes.
#[test]
fn a_carried_bar_is_shown_as_it_will_be_where_it_would_land() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Frame @test_id="page" />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9
                        parent=FILES
                        placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Center)}
                    >
                        <LongBar />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE);
    harness.settle();
    let bar = |harness: &Harness| harness.rect(harness.find("bar"));
    let first = bar(&harness);
    let page = harness.rect(harness.find("page"));

    for (to, edge) in [
        (pos2(10.0, 420.0), DockEdge::Left),
        (pos2(80.0, 420.0), DockEdge::Left),
        (pos2(320.0, 420.0), DockEdge::Right),
        (pos2(200.0, page.top() + 60.0), DockEdge::Top),
    ] {
        let grip = harness.center(harness.find("grip"));
        harness.down(grip, PointerButton::Primary);
        harness.hover(grip + vec2(0.0, -12.0));
        harness.hover(to);
        harness.settle();
        let held = bar(&harness);
        let shown = layout.bar_placement(&9).expect("it is shown");
        assert_eq!(shown.edge(), edge, "its layout says where it is shown");
        harness.hover(to + vec2(2.0, 3.0));
        assert_eq!(bar(&harness), held, "{edge:?}: it lies still there");
        harness.pause(Duration::from_millis(200));
        harness.up(to + vec2(2.0, 3.0), PointerButton::Primary);
        harness.settle();
        let placed = layout.bar_placement(&9).expect("it is placed");
        assert_eq!(placed.edge(), edge);
        assert_eq!(bar(&harness), held, "{edge:?}: as it was shown");
        let long = held.width().max(held.height());
        assert!(long > 300.0, "{edge:?}: {held:?} beside {first:?}");
    }
}
