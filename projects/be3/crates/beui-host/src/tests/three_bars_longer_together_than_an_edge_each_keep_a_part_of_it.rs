use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab};
use dock::styled::{DockBarGrip, DockBarSurface};

#[component]
fn LongBar(id: u64) -> NodeId {
    view! {
        <DockBarSurface label="Long" @test_id={format!("bar.{id}")}>||
            <DockBarGrip />
            <Frame width=120.0 height=24.0 />
        </DockBarSurface>
    }
}

/// The bars at the start and the end of an edge leave the one at its centre a part of it, whose
/// layout settles however little there is: a bar with no room at all grew and was squeezed again.
#[test]
fn three_bars_longer_together_than_an_edge_each_keep_a_part_of_it() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        let at = |align| DockBarPlacement::Beside(DockEdge::Bottom, align);
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="stage">
                        <DockTab id=1u64 title="Stage">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar id=5u64 parent=1u64 placement={at(DockAlign::Start)}>
                        <LongBar id=5u64 />
                    </DockBar>
                    <DockBar id=6u64 parent=1u64 placement={at(DockAlign::Center)}>
                        <LongBar id=6u64 />
                    </DockBar>
                    <DockBar id=7u64 parent=1u64 placement={at(DockAlign::End)}>
                        <LongBar id=7u64 />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    crate::native::fail_unsettled_layout(true);
    let mut harness = Harness::sized(document, vec2(900.0, 300.0));
    harness.settle();
    let bars =
        |harness: &Harness| ["bar.5", "bar.6", "bar.7"].map(|bar| harness.rect(harness.find(bar)));
    let whole = bars(&harness)[1].width();
    for place in [DockBarPlacement::Beside, DockBarPlacement::Over] {
        for (bar, align) in [
            (5, DockAlign::Start),
            (6, DockAlign::Center),
            (7, DockAlign::End),
        ] {
            layout.place_bar(&bar, place(DockEdge::Bottom, align));
        }
        for width in [215.0, 200.0, 301.0, 440.0, 900.0, 260.0] {
            harness.resize(vec2(width, 300.0));
            harness.settle();
            let [start, centre, end] = bars(&harness);
            let said = format!("{width}: {start:?} {centre:?} {end:?}");
            assert!(
                start.max.x <= centre.min.x && centre.max.x <= end.min.x,
                "{said}"
            );
            assert!(start.min.x >= 0.0 && end.max.x <= width, "{said}");
            for bar in [start, centre, end] {
                assert!(
                    bar.width() >= (width / 3.0 - 20.0).min(whole - 0.5),
                    "{said}"
                );
            }
        }
        // Closed down to nothing at once, as a pane is that goes away.
        harness.resize(vec2(4.0, 300.0));
        harness.settle();
        harness.resize(vec2(900.0, 300.0));
        harness.settle();
    }
    crate::native::fail_unsettled_layout(false);
}
