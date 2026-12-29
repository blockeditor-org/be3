use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};

/// Tab 2 holds a dock of the documents 10 and 11, each with a bar, and with one of its own.
fn nested() -> Harness {
    let document = build_node(|| {
        let beside = |edge| DockBarPlacement::Beside(edge, DockAlign::Center);
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()} focus=2u64>
                    <DockPane id="main">
                        <DockTab id=2u64 title="Nested">
                            <dock::Docking layout={DockingLayout::<u64>::new()} focus=11u64>
                                <DockPane id="documents">{closable(10)}{closable(11)}</DockPane>
                                <DockBar id=8u64 parent=10u64 placement={beside(DockEdge::Bottom)}>
                                    <LayerBar name="ten" />
                                </DockBar>
                                <DockBar id=9u64 parent=11u64 placement={beside(DockEdge::Bottom)}>
                                    <LayerBar name="eleven" />
                                </DockBar>
                                <DockBar id=7u64 placement={beside(DockEdge::Bottom)}>
                                    <LayerBar name="around" />
                                </DockBar>
                            </dock::Docking>
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    harness
}

/// The test id of the first menu of a card. A joined tab's is of the number its host gave it.
fn menu_beneath(document: &Document, node: NodeId) -> Option<String> {
    let mut ids = document.node_test_ids(node).iter();
    let menu = ids.find(|id| id.starts_with("dock.switcher.menu."));
    let children = document.children(node).into_iter();
    menu.cloned().or_else(|| {
        children
            .flat_map(|child| menu_beneath(document, child))
            .next()
    })
}

#[test]
fn the_bars_of_two_halves_are_in_each_and_those_around_them_around_both() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = nested();
    let rect = |harness: &Harness, id: &str| harness.rect(harness.find(id));
    let click = |harness: &mut Harness, id: &str| {
        let at = harness.center(harness.find(id));
        harness.click(at);
        harness.settle();
    };
    click(&mut harness, "dock.switch");
    let more = {
        let document = harness.document();
        let root = document.root().expect("the document has a root");
        menu_beneath(document, root).expect("the document not shown has a menu")
    };
    click(&mut harness, &more);
    click(&mut harness, &format!("{more}.dock.put-beside"));
    let splitter = rect(&harness, "dock.halves.splitter");
    let [ten, eleven, around] =
        ["bar.ten", "bar.eleven", "bar.around"].map(|id| rect(&harness, id));
    assert!(
        eleven.bottom() <= splitter.center().y && ten.top() >= splitter.center().y,
        "each is in its half: {eleven:?} {splitter:?} {ten:?}"
    );
    assert!(
        around.top() >= ten.bottom(),
        "it is below both: {around:?} {ten:?}"
    );

    let from = splitter.center();
    harness.touch(TouchPhase::Start, from);
    for step in 1..=4 {
        let down = (PHONE_VIEWPORT.y - from.y) / 4.0 * step as f32;
        harness.touch(TouchPhase::Move, from + vec2(0.0, down));
    }
    harness.touch(TouchPhase::End, pos2(from.x, PHONE_VIEWPORT.y));
    harness.settle();
    assert!(harness.document().find_test_id("bar.ten").is_none());
    let [eleven, around] = ["bar.eleven", "bar.around"].map(|id| rect(&harness, id));
    assert!(eleven.is_positive() && around.is_positive());
}
