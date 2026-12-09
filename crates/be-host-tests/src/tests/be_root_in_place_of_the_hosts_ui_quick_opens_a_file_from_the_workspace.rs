use super::*;

const ROW: &str = "#root.palette.item.";

fn listed(host: &mut HostTest) -> Vec<String> {
    host.tree()
        .lines()
        .filter_map(|line| {
            let at = line.find(ROW)?;
            Some(line[at + ROW.len()..].split_whitespace().next()?.to_owned())
        })
        .collect()
}

#[test]
fn be_root_in_place_of_the_hosts_ui_quick_opens_a_file_from_the_workspace() {
    // With two texts made and the tab of one closed, the workspace's Ctrl+P opens quick open in
    // the one palette the root draws, listing the blocks the stack's instance finds for what is typed
    // (`stack.find-blocks`); choosing the text that is not open opens it in a tab
    // (`stack.open-block`).
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    add_to_my_files(&mut host, "Text");
    host.click("#dock.tab.2.close");
    host.run(&["settle"]);
    host.wait("Tab \"Text\"");
    host.run(&["settle"]);
    assert_eq!(
        host.count("Tab \"Text\""),
        1,
        "one of the two texts is open"
    );
    // The workspace's own focus: its tab menu's button, once the menu closes.
    host.click("#dock.editors.menu");
    host.key("Escape");
    host.key("ctrl+p");
    host.wait("#root.palette.search");
    host.type_text("text");
    host.run(&["settle"]);
    let rows = listed(&mut host);
    assert!(rows.len() >= 2, "quick open lists both texts: {rows:?}");
    host.snapshot("be_root_quick_open_lists_the_blocks_the_host_finds");
    // The open text is listed first: choosing it opens no other tab.
    host.key("Enter");
    host.gone("#root.palette.search");
    host.run(&["settle"]);
    assert_eq!(
        host.count("Tab \"Text\""),
        1,
        "the first row is the text already open"
    );
    host.click("#dock.editors.menu");
    host.key("Escape");
    host.key("ctrl+p");
    host.wait("#root.palette.search");
    host.type_text("text");
    host.run(&["settle"]);
    host.key("Down");
    host.key("Enter");
    host.gone("#root.palette.search");
    host.run(&["settle"]);
    assert_eq!(
        host.count("Tab \"Text\""),
        2,
        "the text that was not open opens in a tab"
    );
    // The command palette lists the host's own rows after every editor's: its theme, which the
    // host switches.
    host.click("#text.surface");
    host.key("ctrl+shift+p");
    host.wait("#root.palette.search");
    host.type_text("settings");
    host.run(&["settle"]);
    let rows = listed(&mut host);
    // The root keys a row by the instance and editor it runs, then the action's id.
    assert!(
        rows.iter().any(|key| key.ends_with("/workspace.settings")),
        "the workspace's Settings is listed from a text's tab: {rows:?}"
    );
    host.key("ctrl+a");
    host.type_text("theme");
    host.run(&["settle"]);
    let rows = listed(&mut host);
    assert!(
        rows.iter().any(|key| key == "host/host.theme"),
        "the host's theme is listed: {rows:?}"
    );
    host.click(&format!("{ROW}host/host.theme"));
    host.gone("#root.palette.search");
    host.run(&["settle"]);
    host.snapshot("be_root_the_theme_action_turns_the_host_light");
    host.close();
}
