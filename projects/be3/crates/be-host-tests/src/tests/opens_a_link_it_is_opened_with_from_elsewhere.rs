use super::*;
use be_lib_window_system::opened::OpenedWith;

#[test]
fn opens_a_link_it_is_opened_with_from_elsewhere() {
    // A person who presses a share link outside of be-host, with be-host running, is asked there
    // before the block opens, as one who pastes the link is.
    let server = server();
    let dev = server.account("Dev");
    let ada = server.account("Ada");
    let mut host = HostTest::device(&dev);
    files_does(&mut host, "new-workspace");
    host.wait("TextInput \"Name\" value=\"New workspace\" focused");
    host.type_text("Team");
    host.key("Enter");
    host.wait("TreeItem \"Team\"");
    host.run(&["click", "TreeItem \"Team\"", "right"]);
    host.click("#file-tree.share");
    host.click("#share.links.make");
    host.wait("#share.links.url");
    let link = share_link(&mut host);
    host.click("#share.close");
    host.synced();

    let dev_device = host;
    let mut host = HostTest::device(&ada);
    host.run(&["settle"]);
    host.open_with(OpenedWith::Link("https://example.com/".to_owned()));
    host.wait("That is not an invite, share or contact link.");
    host.open_with(OpenedWith::Link(link));
    host.wait("Button \"Open\" focused #host.share-link.offered.accept");
    host.key("Enter");
    host.wait("#host.share-link.opened");
    host.key("Escape");
    host.pause(500);
    host.wait("TreeItem \"Team\"");
    host.close();
    dev_device.close();
}
