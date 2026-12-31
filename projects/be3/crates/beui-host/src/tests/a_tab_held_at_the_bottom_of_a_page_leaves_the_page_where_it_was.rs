use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};
use crate::styled::Scroll;

/// A carried tab lands beside a page or among other tabs, never in what the page scrolls to: held at
/// the bottom of one it scrolls neither that page nor its own.
#[test]
fn a_tab_held_at_the_bottom_of_a_page_leaves_the_page_where_it_was() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="pages">
                        <DockTab id=1u64 title="Tab 1">
                            <LongPage id="first" />
                        </DockTab>
                        <DockTab id=2u64 title="Tab 2">
                            <LongPage id="second" />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let root = harness.document().root().expect("the dock was built");
    let top = |harness: &Harness, page: &str| {
        let node = harness.document().find_test_id(page);
        node.and_then(|node| harness.document().node_rect(node))
            .map(|rect| rect.top())
    };
    let first = top(&harness, "first").expect("the first tab is shown");
    let carried = harness.center(dock_tab(harness.document(), root, "Tab 1"));
    let bottom = pos2(WIDE_VIEWPORT.x / 2.0, WIDE_VIEWPORT.y - 4.0);

    harness.down(carried, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(bottom)]);
    for _ in 0..60 {
        harness.frame(Vec::new());
    }
    for page in ["first", "second"] {
        let at = top(&harness, page).filter(|at| *at < first);
        assert_eq!(at, None, "{page} went up while the tab was held");
    }
    harness.up(bottom, PointerButton::Primary);
    harness.frames_to_settle();
    let shown = ["first", "second"].map(|page| top(&harness, page));
    assert!(
        shown.into_iter().flatten().all(|at| at >= first),
        "both start where they did: {shown:?}"
    );
}

#[component]
fn LongPage(id: &'static str) -> NodeId {
    view! {
        <Scroll>
            <Frame @test_id={id} height=4000.0 />
        </Scroll>
    }
}
