use super::*;

#[test]
fn the_storage_page_says_what_the_server_counts() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::own_ui_device(&dev);
    host.click("Tab \"Settings\"");
    host.wait("#settings.storage");
    host.click("#settings.storage");
    host.wait("#settings.storage.used");
    host.wait("#settings.storage.up");
    host.gone("#settings.storage.unknown");
    host.close();
}
