use super::*;

/// The phone's files listed My files before the phone's seal of its new block reached the server,
/// so the listing it kept is older than My files' summary: offline, it lists what that summary
/// references, and what it makes there after.
#[test]
fn a_device_restarted_offline_still_lists_a_block_it_made_offline() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();
    start_adding_to_my_files(&mut phone, "Text");
    phone.type_text("Recipes");
    phone.key("Enter");
    phone.wait("TreeItem \"Recipes\"");
    phone.synced();
    phone.offline();
    phone.restart();
    phone.wait("TreeItem \"Recipes\"");
    start_adding_to_my_files(&mut phone, "Text");
    phone.type_text("Offline");
    phone.key("Enter");
    phone.wait("TreeItem \"Offline\"");
    phone.restart();
    phone.wait("TreeItem \"Recipes\"");
    phone.wait("TreeItem \"Offline\"");
    phone.close();
    laptop.close();
}
