use super::*;

#[test]
fn the_menu_key_opens_a_dock_tabs_menu_beneath_the_tab() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = dock_of(2);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.click(harness.center(harness.find("dock.tab.2")));
    harness.frame(Vec::new());
    focus_dock_tab(&mut harness, "dock.tab.2");
    let tab = harness.rect(harness.find("dock.tab.2"));

    for (key, modifiers) in [
        (Key::ContextMenu, Modifiers::NONE),
        (Key::F10, Modifiers::SHIFT),
    ] {
        harness.key(key, modifiers);
        harness.frame(Vec::new());
        let row = find_text(
            harness.document(),
            dock,
            "Pop out into a window",
            Match::Exact,
        )
        .unwrap_or_else(|| panic!("{key:?} opens the focused tab's menu"));
        let row = harness.rect(row);
        assert!(
            row.min.y >= tab.max.y - 1.0,
            "the menu opens beneath the tab: {row:?} under {tab:?}"
        );
        harness.key(Key::Escape, Modifiers::NONE);
        harness.frame(Vec::new());
        assert!(
            find_text(
                harness.document(),
                dock,
                "Pop out into a window",
                Match::Exact
            )
            .is_none()
        );
    }

    harness.key(Key::ContextMenu, Modifiers::NONE);
    harness.frame(Vec::new());
    let close =
        find_text(harness.document(), dock, "Close tab", Match::Exact).expect("the menu is open");
    harness.click(harness.center(close));
    harness.frame(Vec::new());
    assert!(
        harness.document().find_test_id("dock.tab.2").is_none(),
        "the menu the key opened is the focused tab's"
    );
    assert!(harness.document().find_test_id("dock.tab.1").is_some());
}
