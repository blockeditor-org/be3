use super::*;

/// A block goes into a workspace by changing its content, which a paired device that has only
/// listed it does not hold: offline, it says so instead of making a block that never shows.
#[test]
fn an_offline_device_that_never_opened_a_workspace_is_told_it_cannot_add_to_it() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();

    files_does(&mut laptop, "new-workspace");
    laptop.wait("TextInput \"Name\" value=\"New workspace\" focused");
    laptop.type_text("Plans");
    laptop.key("Enter");
    laptop.synced();
    phone.wait("TreeItem \"Plans\"");
    phone.synced();
    phone.offline();
    let menu = row_menu(&mut phone, "Plans");
    phone.click(&menu);
    phone.click("MenuItem \"Add\"");
    choose_type(&mut phone, "Text");
    phone.wait("hasn't been opened on this device");
    assert!(
        !phone.shown("Pane \"Text\""),
        "a refused block opens no tab"
    );
    phone.run(&["leave"]);
    phone.snapshot("an_offline_device_that_never_opened_a_workspace_is_told_it_cannot_add_to_it");
    phone.close();
    laptop.close();
}
