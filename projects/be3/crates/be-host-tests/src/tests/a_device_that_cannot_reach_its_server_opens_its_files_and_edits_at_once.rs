use super::*;

/// A device whose network drops what it sends, from the moment it starts, opens from what it
/// keeps: My files and the document it had open, which takes edits.
#[test]
fn a_device_that_cannot_reach_its_server_opens_its_files_and_edits_at_once() {
    let server = server();
    let dev = server.account("Dev");
    let mut phone = HostTest::device(&dev);
    add_to_my_files(&mut phone, "Text");
    phone.click("#text.surface");
    phone.type_text("Recipes");
    phone.synced();

    let kept = profiles(&mut phone);
    phone.unreachable();
    // Closing waits for the stalled connection to be given up on, on the real clock.
    phone.restart();
    phone.wait("TreeItem \"Recipes\"");
    // It found the profile it had, rather than making a new one beside it.
    assert_eq!(profiles(&mut phone), kept, "{}", phone.tree());
    phone.click("#text.surface");
    phone.key("ctrl+End");
    phone.type_text(" for soup");
    phone.wait("Recipes for soup");
    phone.close();
}

/// How many device profiles its settings hold, which System in the host menu lists.
fn profiles(host: &mut HostTest) -> usize {
    files_does(host, "host-menu");
    host.click("#host.menu.system");
    host.wait("TreeItem \"Desktop\"");
    let profiles = host.count("TreeItem \"Desktop\"");
    host.click("Tab \"Recipes\"");
    profiles
}
