use beui_reactive::*;

use super::*;

/// The menu a strip too long for its pane ends in, held open, lists its tabs as they are: a tab
/// closed leaves it, one added joins it, a renamed one says its new name, and a row still picks.
#[test]
fn the_open_menu_of_all_tabs_follows_tabs_closed_added_and_renamed() {
    let _root = crate::reactive::RootScope::new();
    let state = StoredCell::new(None);
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        let renamed = create_signal("Tab 3".to_owned());
        let open = create_signal((1..=50).collect::<Vec<u64>>());
        state.set(Some((open, renamed)));
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <dock::DockPane id="tabs">
                        <ForEach value={open}>|id: u64|
                            <dock::DockTab
                                id
                                title={move || match id {
                                    3 => renamed.get(),
                                    _ => format!("Tab {id}"),
                                }}
                            >
                                <Frame @test_id={format!("content.{id}")} />
                            </dock::DockTab>
                        </ForEach>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let (open, renamed) = state.get().expect("the dock is built");
    let row = |id: u64| format!("dock.tabs.all-tabs.tab.{id}");
    let says = |harness: &Harness, id: u64, title: &str| {
        let row = harness.find(&row(id));
        find_text(harness.document(), row, title, Match::Exact).is_some()
    };
    harness.click(harness.center(harness.find("dock.tabs.all-tabs")));
    harness.settle();
    assert!(says(&harness, 2, "Tab 2") && says(&harness, 3, "Tab 3"));
    let change = |harness: &mut Harness, change: &dyn Fn()| {
        with_installed(harness.document_mut(), |_| change());
        harness.settle();
    };

    change(&mut harness, &|| {
        open.update(|open| open.retain(|id| *id != 2))
    });
    assert!(
        harness.document().find_test_id(&row(2)).is_none(),
        "a closed tab leaves the menu"
    );
    change(&mut harness, &|| open.update(|open| open.insert(1, 99)));
    assert!(says(&harness, 99, "Tab 99"), "a tab added joins it");
    change(&mut harness, &|| renamed.set("Notes".to_owned()));
    assert!(says(&harness, 3, "Notes"), "a renamed tab's row says so");

    harness.click(harness.center(harness.find(&row(99))));
    harness.settle();
    assert!(
        harness.document().find_test_id("content.99").is_some(),
        "the row picks the tab added"
    );
}
