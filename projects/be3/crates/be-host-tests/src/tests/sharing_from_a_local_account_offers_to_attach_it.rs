use super::*;

/// A local account has no server to share through: Share offers to attach it to one that has, no menu
/// shows the access a block is viewed at, the files show no Shared with me, and the host menu
/// offers no contacts, share links, agents or new recovery phrase:
/// it has no server, and its key is kept on the device.
#[test]
fn sharing_from_a_local_account_offers_to_attach_it() {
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
    host.snapshot("sharing_from_a_local_account_offers_to_attach_it");
    host.click("Button \"Cancel\"");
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

    // From there the account goes to the pages that attach it, as from the host menu.
    host.run(&["click", "TreeItem \"Text\"", "right"]);
    host.wait("#file-tree.appearance");
    host.click("MenuItem \"Share\"");
    host.click("Button \"Attach to an account\"");
    host.wait("#welcome.sign-in");
    host.close();
}
