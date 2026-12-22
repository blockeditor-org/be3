use super::*;

/// Where be-host keeps the accounts of the block stack's instance its root spawned: the
/// directory it granted the instance (`files("stack")`) under the one it lets its root grant
/// from (`granted`), the database or its log.
const STACK_ACCOUNTS: [&str; 2] = [
    "granted/stack/accounts.sqlite3",
    "granted/stack/accounts.sqlite3-wal",
];

/// Where be-host would keep accounts of its own, in its data directory: the database or its log.
const HOST_ACCOUNTS: [&str; 2] = ["accounts.sqlite3", "accounts.sqlite3-wal"];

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
    // The stack's instance keeps the account in the directory be-host granted it, and be-host
    // keeps none itself.
    host.run(&["settle"]);
    let kept = STACK_ACCOUNTS
        .iter()
        .filter_map(|name| host.data_file(name))
        .filter_map(|path| std::fs::read(path).ok())
        .any(|bytes| bytes.windows(3).any(|window| window == b"Ada"));
    assert!(
        kept,
        "the stack's instance keeps the account in the directory be-host granted it"
    );
    assert!(
        HOST_ACCOUNTS
            .iter()
            .all(|name| host.data_file(name).is_none()),
        "be-host keeps no accounts of its own: the instance holds them"
    );
    host.close();
}
