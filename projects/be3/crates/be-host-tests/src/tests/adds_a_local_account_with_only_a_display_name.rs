use super::*;

/// Opens Manage accounts from the files' menu and adds an account on this device, named Ada,
/// stopping before it is created.
fn name_a_local_account(host: &mut HostTest) {
    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    host.click("#account.local");
    host.click("#account.name");
    host.type_text("Ada");
    let tree = host.tree();
    assert!(!tree.contains("Email address"));
    assert!(!tree.contains("Password"));
    host.crop("Dialog \"Create local account\"");
}

#[test]
fn adds_a_local_account_with_only_a_display_name() {
    // The root asks only for a display name for an account on this device, and the account it
    // creates opens on its organizations with no recovery phrase to write down.
    let mut host = HostTest::start(Options::default());
    name_a_local_account(&mut host);
    host.snapshot("be_root_asks_a_local_account_only_its_display_name");
    host.click("#account.confirm");
    host.wait("Button \"Personal\"");
    assert!(!host.tree().contains("Check that you saved them"));
    // The stack's instance keeps the account in the directory be-host granted it: it lists it
    // again when the root next starts.
    host.restart();
    host.click("#file-tree.host-menu");
    host.click("#host.menu.accounts");
    host.wait("Label value=\"Ada\"");
    host.close();
}
