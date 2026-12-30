use super::*;

#[test]
fn puts_a_contact_offer_aside_and_removes_a_contact() {
    // While a contact link is made, Escape leaves the contacts open, so a link is never left live
    // and unheld. Another account's offer to connect, opened from that link, Cancel puts
    // aside; connected, removing the contact asks first.
    let server = server();
    let dev = server.account("Dev");
    let ada = server.account("Ada");
    let mut dev_device = HostTest::device(&dev);
    dev_device.run(&["settle"]);
    dev_device.click("#file-tree.host-menu");
    dev_device.click("#host.menu.contacts");
    dev_device.wait("Dialog \"Contacts\"");
    // The server never hears the request, so the link is never made meanwhile.
    dev_device.unreachable();
    dev_device.run(&["--no-settle", "click", "#host.contacts.new-link"]);
    dev_device.run(&["--no-settle", "key", "Escape"]);
    dev_device.run(&["--no-settle", "pause", "500"]);
    let waiting = dev_device.tree();
    assert!(
        waiting.contains("Dialog \"Contacts\"") && !waiting.contains("#host.contacts.link "),
        "Escape waits while the link is made:\n{waiting}"
    );
    // Back online, the request cut is answered with why no link was made, which shows: the
    // Escape pressed meanwhile closed nothing. Now Escape closes them.
    dev_device.online();
    dev_device.wait(
        "Label value=\"This needs a connection to the server. Try again once be-host is back online.\"",
    );
    dev_device.wait("Dialog \"Contacts\"");
    dev_device.key("Escape");
    dev_device.pause(500);
    dev_device.gone("Dialog \"Contacts\"");
    let link = make_contact_link(&mut dev_device);

    let mut host = HostTest::device(&ada);
    host.run(&["settle"]);
    open_contact_link(&mut host, &link);
    host.click("#host.contacts.offered.cancel");
    host.gone("AlertDialog \"Connect?\"");
    host.wait("Dialog \"Contacts\"");
    host.gone("Label value=\"Dev\"");
    host.key("Escape");
    host.pause(500);
    host.gone("Dialog \"Contacts\"");

    open_contact_link(&mut host, &link);
    host.click("#host.contacts.offered.accept");
    host.wait("Label value=\"Dev\"");
    host.click("Button \"Remove contact\"");
    host.wait("AlertDialog \"Remove contact?\"");
    host.crop("AlertDialog \"Remove contact?\"");
    host.snapshot("be_root_asks_before_removing_a_contact");
    host.click("Button \"Remove\"");
    host.gone("AlertDialog \"Remove contact?\"");
    host.gone("Label value=\"Dev\"");
    host.close();
    dev_device.close();
}
