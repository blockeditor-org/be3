use super::*;

const DIFFERENT: &str = "This app and the server are different versions.";

/// A server of another build gives a device nothing it has no copy of, which each place says for
/// itself, with the way back: a document never opened in its tab, an organization never opened on
/// a page beside whose reason are the others, and an account that cannot be added in its dialog.
/// No update is offered, as this build knows of none for a server not its own.
#[test]
fn what_a_device_lacks_is_said_in_its_place_while_the_server_runs_another_build() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();
    start_adding_to_my_files(&mut laptop, "Text");
    laptop.type_text("Garden");
    laptop.key("Enter");
    laptop.wait("TreeItem \"Garden\"");
    laptop.synced();
    phone.wait("TreeItem \"Garden\"");
    create_organization(&mut laptop, "Team");
    laptop.synced();
    laptop.close();
    // Listed anew, the phone knows of the organization too.
    phone.restart();
    phone.synced();
    files_does(&mut phone, "host-menu");
    phone.click("#host.menu.switch-organization");
    phone.wait("Button \"Team\"");
    phone.click("Button \"Personal\"");
    phone.wait("TreeItem \"Garden\"");

    phone.served_by_another_build(true);
    phone.click("TreeItem \"Garden\"");
    phone.wait("#workspace.out-of-reach");
    phone.restart();
    files_does(&mut phone, "host-menu");
    phone.click("#host.menu.switch-organization");
    phone.wait(DIFFERENT);
    phone.crop("#root");
    phone.snapshot("the_organizations_of_a_device_show_beside_that_its_server_runs_another_build");
    phone.click("Button \"Team\"");
    phone.wait("There is no copy on this device to open.");
    assert!(!phone.shown("Button \"Get the update\""));
    phone.click("Button \"Switch organization\"");
    phone.click("Button \"Personal\"");
    phone.wait("TreeItem \"Garden\"");

    files_does(&mut phone, "host-menu");
    phone.click("#host.menu.accounts");
    phone.click("Button \"Add account\"");
    phone.click("#account.custom");
    phone.click("#account.server");
    phone.type_text(&server.url());
    phone.key("Enter");
    phone.wait(DIFFERENT);
    phone.close();
}
