use super::*;

/// A local account is attached to another from the menu: the person picks which, sees what is added
/// before anything of that account shows, and opens on it with the files there. The local account
/// is gone from the device then. Going back first opens it as it was.
#[test]
fn the_files_of_a_local_account_are_added_to_another() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    ways_to_an_account(&mut host);
    host.click("#welcome.device");
    host.wait("TreeItem \"My files\"");
    makes_a_folder(&mut host, "Garden");

    let attach = |host: &mut HostTest| {
        files_does(host, "host-menu");
        host.click("#host.menu.attach");
        host.wait("#attach.to.Dev");
    };
    attach(&mut host);
    host.run(&["back"]);
    host.wait("TreeItem \"Garden\"");

    attach(&mut host);
    host.click("#attach.to.Dev");
    host.wait("#attach.all");
    host.gone("#file-tree.search");
    host.snapshot("be_root_shows_what_attaching_adds");
    host.click("#attach.add");
    host.wait("TreeItem \"Garden\"");

    files_does(&mut host, "host-menu");
    host.click("#host.menu.accounts");
    host.wait("#account.open.Dev");
    host.gone("#account.open.Local account");
    host.close();
}
