use super::*;
use crate::primitives::Frame;
use be_lib_window_system::app::SafeArea;
use beui_view::types::InsetSides;

/// What covers a window's edges is told a page once, with the bar's room where the bar is, and the
/// page is drawn on beneath all of it.
#[test]
fn a_stacked_docks_page_reaches_every_edge_of_its_window() {
    let _root = crate::reactive::RootScope::new();
    let page = NodeRef::new();
    let covers = create_signal(Sides::ZERO);
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Frame
                                @node_ref=&page
                                takes_insets={InsetSides::ALL}
                                on_insets={covers}
                            />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let size = vec2(390.0, 600.0);
    let mut harness = Harness::sized(document, size);
    harness.settle();
    let without = covers.get_untracked();
    harness.safe_area = SafeArea {
        left: 12.0,
        top: 24.0,
        right: 16.0,
        bottom: 20.0,
        keyboard: 0.0,
    };
    harness.settle();
    assert_eq!(
        harness.rect(page.get()),
        Rect::from_min_size(Pos2::ZERO, size)
    );
    let covered = covers.get_untracked();
    assert_eq!(
        (covered.left, covered.right, covered.bottom),
        (12.0, 16.0, 20.0)
    );
    assert_eq!(
        covered.top,
        without.top + 24.0,
        "the bar's room and the edge's, once each"
    );
    let fade = harness.rect(harness.find("dock.stack.fade"));
    assert_eq!(fade, Rect::from_min_size(Pos2::ZERO, vec2(size.x, 40.0)));
}
