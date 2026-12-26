use super::*;

#[test]
fn closes_from_its_menu() {
    // With nothing unsaved, the root's Close closes the host through its own close, which
    // asks the login session's power, and the host exits on its own.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    // Not waited on: the host may exit before it answers the click.
    host.run(&["--no-settle", "click", "#host.menu.close"]);
    host.stops();
}
