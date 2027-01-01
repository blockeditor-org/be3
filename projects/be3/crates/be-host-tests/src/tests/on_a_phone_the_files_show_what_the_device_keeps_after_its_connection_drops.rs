use super::*;

/// Going back on a phone closes the document and shows My files again, from what the device
/// keeps whether or not it is connected.
#[test]
fn on_a_phone_the_files_show_what_the_device_keeps_after_its_connection_drops() {
    let server = server();
    let dev = server.account("Dev");
    let mut phone = HostTest::device(&dev);
    add_to_my_files(&mut phone, "Text");
    phone.click("#text.surface");
    phone.type_text("Recipes");
    phone.synced();
    phone.become_a_phone("390x844");
    phone.run(&["settle"]);

    phone.unreachable();
    phone.run(&["--no-settle", "back"]);
    phone.pause(1_000);
    let row = file_row(&mut phone, "My files");
    phone.run(&["--no-settle", "tap", &row]);
    phone.pause(1_000);
    phone.wait("TreeItem \"Recipes\"");
    phone.gone("#editor.loading");

    phone.online();
    phone.synced();
    phone.click("TreeItem \"Recipes\"");
    phone.wait("#text.surface");
    phone.run(&["back"]);
    phone.wait("TreeItem \"Recipes\"");
    phone.gone("#editor.loading");
    phone.close();
}
