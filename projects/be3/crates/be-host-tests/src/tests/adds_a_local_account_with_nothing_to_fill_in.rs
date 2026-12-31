use super::*;

/// An account on this device asks for nothing: it opens on its files at once, with no recovery
/// phrase to write down and named for what it is, and a second is told from the first.
#[test]
fn adds_a_local_account_with_nothing_to_fill_in() {
    let mut host = HostTest::start(Options::default());
    for name in ["Local account", "Local account 2"] {
        ways_to_an_account(&mut host);
        host.click("#welcome.device");
        host.wait("TreeItem \"My files\"");
        // The account is kept: the root lists it again when it next starts.
        host.restart();
        files_does(&mut host, "host-menu");
        host.click("#host.menu.accounts");
        host.wait(&format!("Label value=\"{name}\""));
        host.click(&format!("#account.open.{name}"));
        host.wait("TreeItem \"My files\"");
    }
    host.close();
}
