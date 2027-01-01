use super::*;

/// A block goes into a folder by changing its content, which a paired device that has only
/// listed it does not hold: offline, it says so instead of making a block that never shows.
#[test]
fn an_offline_device_that_never_opened_a_folder_is_told_it_cannot_add_to_it() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();

    for (into, name) in [("My files", "Plans"), ("Plans", "Drafts")] {
        let menu = row_menu(&mut laptop, into);
        laptop.click(&menu);
        laptop.click("#file-tree.more");
        laptop.click("MenuItem \"Add\"");
        choose_type(&mut laptop, "Folder");
        laptop.wait("TextInput \"Name\" value=\"Folder\" focused");
        laptop.type_text(name);
        laptop.key("Enter");
        laptop.wait(&format!("TreeItem \"{name}\""));
    }
    laptop.synced();
    // It lists what is in the folder above, and has read nothing of the one in that.
    let plans = "TreeItem \"Plans\" description=\"1 item\"";
    phone.wait(plans);
    phone.offline();
    let row = file_row(&mut phone, "Plans");
    phone.click(&row);
    phone.key("ArrowRight");
    phone.wait("TreeItem \"Drafts\"");
    let menu = row_menu(&mut phone, "Drafts");
    phone.click(&menu);
    phone.click("#file-tree.more");
    phone.click("MenuItem \"Add\"");
    choose_type(&mut phone, "Text");
    phone.wait("hasn't been opened on this device");
    assert!(
        !phone.shown("Pane \"Text\""),
        "a refused block opens no tab"
    );
    phone.run(&["leave"]);
    phone.snapshot("an_offline_device_that_never_opened_a_folder_is_told_it_cannot_add_to_it");
    phone.close();
    laptop.close();
}
