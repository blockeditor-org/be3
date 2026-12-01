use super::*;

/// Opens the organizations from the files' host menu and paints where an invite link is
/// pasted, as `painted`.
fn show_where_an_invite_link_goes(host: &mut HostTest, painted: &str) {
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-organization");
    host.wait("#host.join.link");
    host.crop("#host.join");
    host.snapshot(painted);
}

#[test]
fn be_root_in_place_of_the_hosts_ui_takes_an_invite_link_on_its_organizations() {
    // The root's organizations take an invite link.
    let mut host = HostTest::start(Options::default());
    show_where_an_invite_link_goes(&mut host, "be_roots_organizations_take_an_invite_link");
    host.close();
}
