use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_the_link_to_send_the_invited_person() {
    // The test makes an organization; the root's Invite member makes the link at once and shows it,
    // as text and as a QR code, as be-host's does
    // (an_invitation_shows_the_link_to_send_the_invited_person).
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    create_organization(&mut host, "Team");
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.invite");
    host.wait("#host.invite.link");
    host.wait("#host.invite.qr");
    host.crop("#host.invite.help");
    host.snapshot("be_root_shows_the_link_to_send_the_invited_person");
    host.close();
}
