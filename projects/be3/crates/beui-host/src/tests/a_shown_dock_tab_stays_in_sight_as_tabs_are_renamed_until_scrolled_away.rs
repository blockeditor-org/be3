use super::*;

/// The tab of a document grows as it is named, and so may those beside it. Neither leaves the
/// shown one under the button of all tabs, unless the person scrolled away from it.
#[test]
fn a_shown_dock_tab_stays_in_sight_as_tabs_are_renamed_until_scrolled_away() {
    let _root = crate::reactive::RootScope::new();
    let titles = create_signal((1..=16).map(|id| format!("Text {id}")).collect::<Vec<_>>());
    let dock = NodeRef::new();
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="tabs">
                        <ForEach value={(1..=16).collect::<Vec<u64>>()}>|id: u64|
                            <dock::DockTab
                                id
                                title={move || titles.with(|titles| titles[id as usize - 1].clone())}
                            >
                                <Frame />
                            </dock::DockTab>
                        </ForEach>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(900.0, 800.0));
    harness.settle();
    let rename = |harness: &mut Harness, tab: usize, title: &str| {
        titles.update(|titles| titles[tab - 1] = title.to_owned());
        harness.settle();
    };
    let tab = |harness: &Harness| {
        let title = titles.with_untracked(|titles| titles[15].clone());
        find_text(harness.document(), dock.get(), &title, Match::Exact).map(|tab| harness.rect(tab))
    };
    let shown = |harness: &Harness| {
        let Some(tab) = tab(harness) else {
            return false;
        };
        let end = match harness.document().find_test_id("dock.tabs.all-tabs") {
            Some(all) => harness.rect(all).left(),
            None => 900.0,
        };
        tab.left() >= 0.0 && tab.right() <= end
    };

    let all = harness.find("dock.tabs.all-tabs");
    harness.click(harness.center(all));
    harness.settle();
    let last = harness.find("dock.tabs.all-tabs.tab.16");
    harness.click(harness.center(last));
    harness.settle();
    rename(&mut harness, 16, "A document of a long name");
    assert!(shown(&harness), "its own tab grew");
    rename(&mut harness, 2, "Another document of a long name");
    assert!(shown(&harness), "a tab before it grew");

    let over = tab(&harness).expect("the tab is shown").center();
    harness.scroll_at(over, Vec2::new(4000.0, 0.0), Modifiers::NONE);
    harness.settle();
    assert!(!shown(&harness), "the person scrolled to the first tabs");
    rename(&mut harness, 16, "A document of a much longer name");
    rename(&mut harness, 1, "One more of a long name");
    assert!(!shown(&harness), "what the person scrolled to stays");
}
