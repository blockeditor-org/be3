use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout, Entry, TabId, Tree};
use crate::dock_host::unstyled::DockApi;

/// Tabs 1, 2 and 3 on the left and tab 4 on the right. The place is chosen from where the tabs
/// rested, so the one under the pointer stays there.
#[test]
fn a_tab_let_go_on_the_middle_of_another_goes_into_it() {
    let _root = crate::reactive::RootScope::new();
    let dock = NodeRef::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        let tab = move |id: u64| {
            view! {
                <DockTab id title={format!("Tab {id}")}>
                    <Frame @test_id={format!("content.{id}")} />
                </DockTab>
            }
        };
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <DockSplit id="split">
                        <DockPane id="left">{tab(1)}{tab(2)}{tab(3)}</DockPane>
                        <DockPane id="right">{tab(4)}</DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let dock = dock.get();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let label =
        |harness: &Harness, title: &str| harness.rect(dock_tab(harness.document(), dock, title));
    let left = |harness: &Harness| {
        let state = harness.document().api::<DockApi>(dock).state();
        state.leaves(state.main())[0]
    };
    let entries = |harness: &Harness| {
        let state = harness.document().api::<DockApi>(dock).state();
        state.entries(left(harness))
    };
    let held = |harness: &Harness, entry: Entry| {
        let state = harness.document().api::<DockApi>(dock).state();
        let Entry::Group(group) = entry else {
            panic!("a tab of several, not {entry:?}");
        };
        let panes = state.tree_leaves(Tree::Group(group));
        assert_eq!(panes.len(), 1, "in one pane");
        state.entries(panes[0])
    };
    let tab = |id: u64| Entry::Tab(TabId::new(id));

    // The arrows that move it one place pass over the places into a tab.
    focus_dock_tab(&mut harness, "dock.tab.1");
    for (key, order) in [(Key::ArrowRight, [2, 1, 3]), (Key::ArrowLeft, [1, 2, 3])] {
        let modifiers = Modifiers {
            shift: true,
            ..Modifiers::CTRL
        };
        harness.key(key, modifiers);
        harness.frames_to_settle();
        assert_eq!(entries(&harness), order.map(tab));
    }

    // Over the middle of a tab of its own row, that tab is shown as it would be; past it, it moves
    // aside.
    let home = label(&harness, "Tab 1");
    let onto = label(&harness, "Tab 2");
    harness.down(home.center(), PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(onto.center())]);
    harness.frames_to_settle();
    // It holds both, and stands where the carried one was, whose own place closes.
    let both = label(&harness, "Tab 1 +1");
    assert_eq!(both.left(), home.left());
    let past = pos2(onto.right() + 4.0, onto.center().y);
    harness.frame(vec![Input::PointerMoved(past)]);
    harness.frames_to_settle();
    assert!(label(&harness, "Tab 2").left() < onto.left() - 10.0);
    harness.frame(vec![Input::PointerMoved(onto.center())]);
    harness.up(onto.center(), PointerButton::Primary);
    harness.frames_to_settle();
    assert_eq!(
        label(&harness, "Tab 1 +1"),
        both,
        "it stays as it was shown"
    );
    let [group, three] = entries(&harness)[..] else {
        panic!("two tabs, not {:?}", entries(&harness));
    };
    assert_eq!(three, tab(3));
    assert_eq!(held(&harness, group), vec![tab(2), tab(1)]);

    // The only tab of another pane.
    let from = label(&harness, "Tab 4").center();
    let onto = label(&harness, "Tab 3").center();
    harness.down(from, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(onto)]);
    harness.frames_to_settle();
    harness.up(onto, PointerButton::Primary);
    harness.frames_to_settle();
    assert_eq!(held(&harness, entries(&harness)[1]), vec![tab(3), tab(4)]);

    // A tab of several gives another all it holds.
    let from = label(&harness, "Tab 1 +1").center();
    let onto = label(&harness, "Tab 4 +1").center();
    harness.drag(from, onto);
    harness.frames_to_settle();
    let [group] = entries(&harness)[..] else {
        panic!("one tab, not {:?}", entries(&harness));
    };
    assert_eq!(held(&harness, group).len(), 4);
}
