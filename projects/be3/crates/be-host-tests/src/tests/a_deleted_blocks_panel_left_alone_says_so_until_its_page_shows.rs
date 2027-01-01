use super::*;

const DELETED_BAR: &str = "GenericContainer #workspace.deleted at";

/// A panel in a window of its own says that its document is deleted while no page of that shows.
#[test]
fn a_deleted_blocks_panel_left_alone_says_so_until_its_page_shows() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.wait("#text.surface");
    open_beui_demo(&mut host);
    let more = row_menu(&mut host, "beui demo");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.wait("#workspace.deleted.restore");
    let ids = host.run(&["ids"]);
    let grip = ids
        .split_whitespace()
        .map(|id| id.trim_start_matches('#'))
        .find(|id| id.starts_with("dock.grip.") && id.ends_with("/catalog"))
        .map(|id| format!("#{id}"))
        .expect("the demo's components have a grip in the workspace dock");
    host.run(&["click", &grip, "right"]);
    host.click("MenuItemCheckBox \"Locked\"");
    host.gone("MenuItemCheckBox \"Locked\"");
    host.run(&["click", "Tab \"Components\"", "right"]);
    host.click("MenuItem \"Pop out into a window\"");
    host.run(&["settle"]);
    let said = host.place("#workspace.deleted");
    assert_eq!(host.count(DELETED_BAR), 1);
    host.click("Tab \"Text\"");
    host.wait("#text.surface");
    host.run(&["settle"]);
    assert_eq!(host.count(DELETED_BAR), 1);
    let alone = host.place("#workspace.deleted");
    assert_ne!(alone, said, "the panel says it");
    host.snapshot("a_deleted_blocks_panel_left_alone_says_so_until_its_page_shows");
    host.close();
}
