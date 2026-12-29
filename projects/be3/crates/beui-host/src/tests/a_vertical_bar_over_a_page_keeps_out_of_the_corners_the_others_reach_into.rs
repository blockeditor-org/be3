use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab};
use dock::styled::{DockBarGrip, DockBarSurface};

#[component]
fn SizedBar(id: u64, width: f32, height: f32) -> NodeId {
    view! {
        <DockBarSurface label="Sized" @test_id={format!("bar.{id}")}>||
            <DockBarGrip />
            <Frame width height />
        </DockBarSurface>
    }
}

/// Bars along the top and bottom keep their place. One along a side is at its centre while that
/// is clear of them, goes aside where it would meet one, and is shorter than its tools only with
/// too little between them.
#[test]
fn a_vertical_bar_over_a_page_keeps_out_of_the_corners_the_others_reach_into() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        let over = DockBarPlacement::Over;
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="stage">
                        <DockTab id=1u64 title="Stage">
                            <Frame @test_id="page" />
                        </DockTab>
                    </DockPane>
                    <DockBar id=5u64 parent=1u64 placement={over(DockEdge::Top, DockAlign::Start)}>
                        <SizedBar id=5u64 width=60.0 height=24.0 />
                    </DockBar>
                    <DockBar id=6u64 parent=1u64 placement={over(DockEdge::Top, DockAlign::End)}>
                        <SizedBar id=6u64 width=60.0 height=24.0 />
                    </DockBar>
                    <DockBar
                        id=7u64
                        parent=1u64
                        placement={over(DockEdge::Right, DockAlign::Center)}
                    >
                        <SizedBar id=7u64 width=24.0 height=200.0 />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    crate::native::fail_unsettled_layout(true);
    let mut harness = Harness::sized(document, vec2(600.0, 700.0));
    harness.settle();
    let read = |harness: &Harness| {
        let page = harness.rect(harness.find("page"));
        let bars = ["bar.5", "bar.6", "bar.7"];
        (page, bars.map(|bar| harness.rect(harness.find(bar))))
    };
    let (page, [_, top, side]) = read(&harness);
    let (whole, corner) = (side.height(), top.size());
    let margin = top.min.y - page.min.y;
    let bar_above = 700.0 - page.height();
    let tall = |page: f32| vec2(600.0, page + bar_above);
    let least_centred = whole + 2.0 * (margin + corner.y + margin);
    let least_whole = whole + 3.0 * margin + corner.y;

    for edge in [DockEdge::Right, DockEdge::Left] {
        for align in DockAlign::ALL {
            layout.place_bar(&7, DockBarPlacement::Over(edge, align));
            for height in [
                600.0,
                least_centred,
                least_centred - 20.0,
                least_whole,
                least_whole - 40.0,
                600.0,
            ] {
                harness.resize(tall(height));
                harness.settle();
                let (page, [start, end, side]) = read(&harness);
                let said = format!("{edge:?} {align:?} in {height}: {start:?} {end:?} {side:?}");
                for (top, near) in [
                    (start, start.min.x - page.min.x),
                    (end, page.max.x - end.max.x),
                ] {
                    assert_eq!(top.size(), corner, "{said}");
                    assert!((near - margin).abs() < 0.5, "it keeps its place, {said}");
                    assert!(!top.intersects(side), "{said}");
                }
                assert!(
                    side.min.y >= start.max.y + margin - 0.5
                        && side.max.y <= page.max.y - margin + 0.5,
                    "it lies between the bars above and the edge below, {said}"
                );
                let length = whole.min(page.height() - 3.0 * margin - corner.y);
                assert!((side.height() - length).abs() < 1.0, "{said}");
                if align == DockAlign::Center && height >= least_centred {
                    assert!((side.center().y - page.center().y).abs() < 1.0, "{said}");
                }
            }
        }
    }

    // Across from the corner that a bar reaches into, it has the whole edge.
    layout.place_bar(
        &7,
        DockBarPlacement::Over(DockEdge::Right, DockAlign::Start),
    );
    layout.place_bar(&6, DockBarPlacement::Over(DockEdge::Top, DockAlign::Start));
    harness.resize(tall(600.0));
    harness.settle();
    let (page, [_, _, side]) = read(&harness);
    assert!((side.min.y - page.min.y - margin).abs() < 0.5, "{side:?}");
    crate::native::fail_unsettled_layout(false);
}
