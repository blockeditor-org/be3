use super::*;

#[test]
fn a_note_made_while_a_device_is_offline_reaches_it_once_it_reconnects() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();

    phone.wait("Button \"Account and settings\"");
    phone.offline();
    phone.wait("Button \"Account and settings, syncing is held up\"");
    start_adding_to_my_files(&mut laptop, "Text");
    laptop.type_text("Packing list");
    laptop.key("Enter");
    laptop.wait("TreeItem \"Packing list\"");
    laptop.synced();
    assert!(
        !phone.shown("Packing list"),
        "nothing reaches a device while it is offline"
    );

    phone.online();
    phone.synced();
    phone.gone("Button \"Account and settings, syncing is held up\"");
    phone.click("#file-tree.search");
    phone.type_text("Packing");
    phone.wait("ListBoxOption \"Packing list");
    phone.run(&["leave"]);
    phone.crop("#picker.child");
    phone.snapshot("a_note_made_while_a_device_is_offline_reaches_it_once_it_reconnects");
    phone.close();
    laptop.close();
}
