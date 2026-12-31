use super::*;

#[test]
fn an_invitations_contact_link_offers_the_block_it_shares_in_its_place() {
    // Dev shares a workspace with someone new: the one link makes them a contact, and then the block
    // is offered in the place of Contacts, also to someone who closed Contacts right after Connect.
    let server = server();
    let dev = server.account("Dev");
    let mut dev_device = HostTest::device(&dev);
    files_does(&mut dev_device, "new-workspace");
    dev_device.wait("TextInput \"Name\" value=\"New workspace\" focused");
    dev_device.type_text("Showcase");
    dev_device.key("Enter");
    dev_device.wait("TreeItem \"Showcase\"");
    for (name, closes) in [("Ada", false), ("Bo", true)] {
        dev_device.run(&["click", "TreeItem \"Showcase\"", "right"]);
        dev_device.click("#file-tree.section.share");
        dev_device.click("#share.invite");
        dev_device.wait("#share.invite.help");
        let link = link_shown(&mut dev_device, "#contact/");
        dev_device.click("#share.close");
        dev_device.synced();

        if closes {
            // So Contacts is closed before it hears that the contact was made.
            server.slow(std::time::Duration::from_millis(500));
        }
        let mut host = HostTest::device(&server.account(name));
        host.run(&["settle"]);
        open_contact_link(&mut host, &link);
        if closes {
            host.run(&["--no-settle", "click", "#host.contacts.offered.accept"]);
            host.run(&["--no-settle", "key", "Escape"]);
            host.run(&["--no-settle", "wait", "not", "Dialog \"Contacts\""]);
            assert!(!host.tree().contains("#host.share-link.offer"));
        } else {
            host.click("#host.contacts.offered.accept");
        }
        host.wait("#host.share-link.offer");
        host.gone("Dialog \"Contacts\"");
        host.click("#host.share-link.offered.accept");
        host.wait("#host.share-link.opened");
        host.key("Escape");
        host.pause(500);
        host.wait("TreeItem \"Showcase\"");
        host.close();
    }
    dev_device.close();
}
