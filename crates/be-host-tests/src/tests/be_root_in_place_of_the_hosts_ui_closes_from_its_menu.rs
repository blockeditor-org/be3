use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_closes_from_its_menu() {
    // With nothing unsaved, the root's Close closes the host through its own close, which
    // asks the login session's power, and the host exits on its own.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.close");
    host.stops();
}
