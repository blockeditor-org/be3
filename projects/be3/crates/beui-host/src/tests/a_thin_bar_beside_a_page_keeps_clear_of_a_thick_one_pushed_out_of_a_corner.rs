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

/// The bar along the top ends short of the thin one in the middle of the side, and over the thick
/// one at its start.
#[test]
fn a_thin_bar_beside_a_page_keeps_clear_of_a_thick_one_pushed_out_of_a_corner() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        let over = DockBarPlacement::Over;
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="stage">
                        <DockTab id=1u64 title="Stage">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar id=5u64 parent=1u64 placement={over(DockEdge::Top, DockAlign::Center)}>
                        <SizedBar id=5u64 width=380.0 height=24.0 />
                    </DockBar>
                    <DockBar id=6u64 parent=1u64 placement={over(DockEdge::Left, DockAlign::Start)}>
                        <SizedBar id=6u64 width=120.0 height=160.0 />
                    </DockBar>
                    <DockBar
                        id=7u64
                        parent=1u64
                        placement={over(DockEdge::Left, DockAlign::Center)}
                    >
                        <SizedBar id=7u64 width=24.0 height=260.0 />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, vec2(600.0, 700.0));
    harness.settle();
    let [top, thick, thin] = ["bar.5", "bar.6", "bar.7"].map(|bar| harness.rect(harness.find(bar)));
    let said = format!("{top:?} {thick:?} {thin:?}");
    assert!(
        thin.max.x < top.min.x && top.min.x < thick.max.x,
        "only the thick one is under the top one: {said}"
    );
    assert!(thick.min.y > top.max.y, "{said}");
    assert!(thin.min.y > thick.max.y, "{said}");
}
