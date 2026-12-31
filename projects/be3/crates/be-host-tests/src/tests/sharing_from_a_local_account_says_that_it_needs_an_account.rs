use super::*;

/// A local account has no server to share through: Share says that it needs an account, no menu
/// shows the access a block is viewed at, the files show no Shared with me, and the host menu
/// offers no contacts, share links, agents or new recovery phrase:
/// it has no server, and its key is kept on the device.
#[test]
fn sharing_from_a_local_account_says_that_it_needs_an_account() {
    let mut host = HostTest::start(Options::default());
    ways_to_an_account(&mut host);
    host.click("#welcome.device");
    host.wait("TreeItem \"My files\"");
    assert!(
        !host.tree().contains("Shared with me"),
        "a local account's files show Shared with me"
    );
    files_does(&mut host, "host-menu");
    host.wait("#host.menu.status");
    host.gone("#host.menu.share-link");
    host.gone("#host.menu.contacts");
    host.gone("#host.menu.recovery-phrase");
    host.gone("#host.menu.agents");
    host.key("Escape");
    host.gone("#host.menu.status");
    add_to_my_files(&mut host, "Text");
    host.run(&["click", "TreeItem \"Text\"", "right"]);
    host.wait("#file-tree.appearance");
    host.click("MenuItem \"Share\"");
    host.wait("Dialog \"Sharing needs an account\"");
    host.snapshot("sharing_from_a_local_account_says_that_it_needs_an_account");
    host.click("Button \"OK\"");
    host.gone("Dialog \"Sharing needs an account\"");

    // The document's own tab menu does not say the access it is viewed at.
    host.click(MORE);
    host.wait("MenuItem \"File details\"");
    let tree = host.tree();
    assert!(
        !tree.contains("Access:"),
        "a local account's tab menu offers Access:\n{tree}"
    );
    host.key("Escape");
    host.close();
}
