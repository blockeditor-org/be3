use super::*;

const SENTENCE: &str =
    "The data on this device was made by another version of the app or is damaged. Update the app, or start over.";

/// A device of a server's account whose copy this build does not read says so, and once the person
/// starts over has all of it from the server again, still signed in.
#[test]
fn a_device_whose_copy_does_not_read_downloads_it_again_once_started_over() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    host.synced();
    host.restart_over("be-refs.sqlite3", "UPDATE refs SET value = x'07'", SENTENCE);
    host.gone("ProgressIndicator");
    host.click("Button \"Start over on this device...\"");
    host.wait("It is downloaded again from the server");
    host.click("Button \"Delete\"");
    host.wait("TreeItem \"Recipes\"");
    host.close();
}
