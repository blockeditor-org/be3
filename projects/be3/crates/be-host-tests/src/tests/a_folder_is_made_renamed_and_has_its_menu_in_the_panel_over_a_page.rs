use super::*;

/// Each opens and closes something over the panel, which has the keyboard, and the panel stays.
#[test]
fn a_folder_is_made_renamed_and_has_its_menu_in_the_panel_over_a_page() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    host.run(&["resize", "820x720"]);
    host.wait("#dock.editors.beside");
    glide(&mut host);
    host.click("#dock.editors.beside");
    host.wait("#dock.over");
    glide(&mut host);

    host.click("TreeItem \"My files\" > Button \"New here\"");
    choose_type(&mut host, "Folder");
    host.wait("TextInput \"Name\" value=\"Folder\" focused");
    host.type_text("Plans");
    host.key("Enter");
    host.wait("TreeItem \"Plans\" focused");
    assert!(host.shown("#dock.over"), "{}", host.tree());

    let menu = row_menu(&mut host, "Plans");
    host.click(&menu);
    host.wait("MenuItem \"Rename\"");
    host.key("Escape");
    host.gone("MenuItem \"Rename\"");
    assert!(host.shown("#dock.over"), "{}", host.tree());

    host.click(&menu);
    host.click("MenuItem \"Rename\"");
    host.wait("TextInput \"Name\" value=\"Plans\" focused");
    host.type_text("Trips");
    host.key("Enter");
    host.wait("TreeItem \"Trips\"");
    assert!(host.shown("#dock.over"), "{}", host.tree());

    host.run(&["click", "700,500"]);
    host.gone("#dock.over");
    host.close();
}
