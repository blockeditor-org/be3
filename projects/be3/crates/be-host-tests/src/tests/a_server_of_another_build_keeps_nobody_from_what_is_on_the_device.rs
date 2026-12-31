use super::*;

/// Opens the organization `name` from the host menu's list of those this device knows.
fn switch_to(host: &mut HostTest, name: &str) {
    files_does(host, "host-menu");
    host.click("#host.menu.switch-organization");
    host.click(&format!("Button \"{name}\""));
    host.wait("#file-tree.search");
}

/// A device whose server was updated before it is only offline to it: started again it opens its
/// workspace, takes edits and new documents and keeps them, and its other organization and its
/// account open as well. All of it syncs once the builds are the same.
#[test]
fn a_server_of_another_build_keeps_nobody_from_what_is_on_the_device() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    create_organization(&mut host, "Team");
    add_named_text(&mut host, "Minutes");
    switch_to(&mut host, "Personal");
    add_named_text(&mut host, "Recipes");
    host.click("#text.surface");
    host.type_text("Soup");
    host.synced();

    host.served_by_another_build(true);
    host.restart();
    host.wait_still(OTHER_BUILD_TOAST);
    host.click(&format!("{OTHER_BUILD_TOAST}.dismiss"));
    host.click("#file-tree.files > TreeItem \"Recipes\"");
    host.wait("Soup");
    host.click("#text.surface");
    host.key("ctrl+End");
    host.type_text(" and bread");
    add_named_text(&mut host, "Shopping");

    host.restart();
    host.wait("TreeItem \"Shopping\"");
    host.click("#file-tree.files > TreeItem \"Recipes\"");
    host.wait("Soup and bread");
    switch_to(&mut host, "Team");
    host.wait("TreeItem \"Minutes\"");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.accounts");
    host.click("#account.open.Dev");
    host.wait("TreeItem \"Minutes\"");
    switch_to(&mut host, "Personal");
    host.wait("TreeItem \"Shopping\"");

    host.served_by_another_build(false);
    host.synced();
    let mut other = host.another_device();
    other.click("#file-tree.files > TreeItem \"Recipes\"");
    other.wait("Soup and bread");
    other.wait("TreeItem \"Shopping\"");
    other.close();
    host.close();
}

fn add_named_text(host: &mut HostTest, name: &str) {
    start_adding_to_my_files(host, "Text");
    host.type_text(name);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{name}\""));
}
