use super::*;

/// An account is detached from its server from the menu: the page says what that means before
/// anything of it is done, and Cancel opens it as it was. Detached, the device goes on with a local
/// account that has the files, offers to attach it, and no longer has the other.
#[test]
fn an_account_goes_on_without_its_server() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    makes_a_folder(&mut host, "Garden");

    let detach = |host: &mut HostTest| {
        files_does(host, "host-menu");
        host.click("#host.menu.detach");
        host.wait("#detach.all");
        host.gone("#file-tree.host-menu");
    };
    detach(&mut host);
    host.snapshot("be_root_tells_what_detaching_means");
    host.click("#detach.cancel");
    host.wait("TreeItem \"Garden\"");

    detach(&mut host);
    host.click("#detach.start");
    host.wait("TreeItem \"Garden\"");
    files_does(&mut host, "host-menu");
    host.wait("#host.menu.attach");
    host.gone("#host.menu.detach");
    host.close();
}
