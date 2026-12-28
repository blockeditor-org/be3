use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};

/// The keyboard comes to a bar over a page where the page's edge is: to one along its top or left
/// before the page, to one along its right or bottom after it.
#[test]
fn a_stacked_docks_bars_along_the_top_and_left_come_before_its_page() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <styled::Button label="Page" @test_id={"page"} />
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
        let (page, bar) = (harness.find("page"), harness.find("bar.9"));
        let mut met = Vec::new();
        // Twice around the window, from wherever the focus is: what follows the page's bar in the
        // round that begins at the dock's title.
        for _ in 0..24 {
            harness.key(Key::Tab, Modifiers::NONE);
            harness.settle();
            let within = harness.document().focus_ancestry();
            let title = harness.find("dock.stack");
            for (name, node) in [("title", title), ("page", page), ("bar", bar)] {
                let inside = |held: &NodeId| {
                    std::iter::successors(Some(*held), |held| {
                        harness.document().arena.parent(*held)
                    })
                    .any(|held| held == node)
                };
                if within.first().is_some_and(inside) && met.last() != Some(&name) {
                    met.push(name);
                }
            }
        }
        let title = met.iter().position(|met| *met == "title");
        let title = title.unwrap_or_else(|| panic!("Tab reaches the title: {met:?}"));
        let expected = match at {
            DockEdge::Top | DockEdge::Left => ["title", "bar", "page"],
            DockEdge::Right | DockEdge::Bottom => ["title", "page", "bar"],
        };
        assert_eq!(met.get(title..title + 3), Some(&expected[..]), "{at:?}");
    }
}
