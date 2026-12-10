use super::*;

/// A local account has no server to share through, so neither the files' section menu, a
/// block's menu nor its tab's menu offers Share or the access it is viewed at, the files show
/// no Shared with me, and the host menu offers no contacts, share links, agents or new recovery phrase:
/// it has no server, and its key is kept on the device.
#[test]
fn a_local_accounts_block_menus_offer_no_share() {
    let mut host = HostTest::start(Options::default());
    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    host.click("#account.local");
    host.click("#account.name");
    host.type_text("Ada");
    host.click("#account.confirm");
    host.click("Button \"Personal\"");
    host.wait("TreeItem \"My files\"");
    assert!(
        !host.tree().contains("Shared with me"),
        "a local account's files show Shared with me"
    );
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.gone("#host.menu.share-link");
    host.gone("#host.menu.contacts");
    host.gone("#host.menu.recovery-phrase");
    host.gone("#host.menu.agents");
    host.key("Escape");
    host.gone("#host.menu.status");
    host.run(&["click", "TreeItem \"My files\"", "right"]);
    host.wait("#file-tree.section.rename");
    host.gone("#file-tree.section.share");
    host.key("Escape");
    host.gone("#file-tree.section.rename");

    add_to_my_files(&mut host, "Text");
    host.run(&["click", "TreeItem \"Text\"", "right"]);
    host.wait("#file-tree.appearance");
    let tree = host.tree();
    assert!(
        tree.contains("\"Rename\"") && !tree.contains("\"Share\""),
        "a local account's block menu offers Share:\n{tree}"
    );
    host.snapshot("a_local_accounts_block_menus_offer_no_share");
    host.key("Escape");
    host.gone("#file-tree.appearance");

    // The document's own tab menu offers neither Share nor the access it is viewed at.
    host.click(MORE);
    host.wait("MenuItem \"File details\"");
    let tree = host.tree();
    assert!(
        !tree.contains("\"Share\"") && !tree.contains("Access:"),
        "a local account's tab menu offers Share or Access:\n{tree}"
    );
    host.key("Escape");
    host.close();
}
