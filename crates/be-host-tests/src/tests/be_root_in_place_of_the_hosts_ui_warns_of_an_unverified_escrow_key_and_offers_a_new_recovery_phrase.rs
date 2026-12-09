use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_warns_of_an_unverified_escrow_key_and_offers_a_new_recovery_phrase()
 {
    // A member the server added, whom no invitation signed in, cannot verify the
    // organization's escrow key, which the host menu says. Its New recovery phrase asks the
    // block stack for one, which Cancel and Escape put aside; while the accounts show, no menu does.
    let server = server();
    let dev = server.account("Dev");
    let grace = server.account("Grace");
    let mut host = HostTest::device(&dev);
    create_organization(&mut host, "Team");
    server.add_member(&dev, "Team", &grace);
    host.run(&["settle"]);
    host.close();
    let mut host = HostTest::device(&grace);
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-organization");
    host.click("Button \"Team\"");
    host.wait("#file-tree.host-menu");
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.escrow-warning");
    host.crop("#host-menu.child");
    host.snapshot("be_root_warns_its_escrow_key_is_not_verified");

    host.click("#host.menu.recovery-phrase");
    host.wait("Heading \"New recovery phrase\"");
    host.click("Button \"Cancel\"");
    host.gone("Heading \"New recovery phrase\"");
    host.wait("#file-tree.host-menu");
    // Escape cancels it too, and the menu opens again after.
    host.click("#file-tree.host-menu");
    host.click("#host.menu.recovery-phrase");
    host.wait("Heading \"New recovery phrase\"");
    host.key("Escape");
    host.gone("Heading \"New recovery phrase\"");
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.key("Escape");

    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.wait("Button \"Add account\"");
    host.gone("#file-tree.host-menu");
    host.gone("Button \"Menu\"");
    host.close();
}
