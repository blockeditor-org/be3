use be_sdk_root_testing::{CORE_SHOWS, SESSION_SHOWN, STACK_ACCOUNT};

use super::*;

/// The root built on be-sdk-root (crates/be-sdk-root-testing), staged as an app.
const ROOT: &str = "be3.root-testing";

/// Where be-host keeps the accounts of the block stack's instance its root spawned: the
/// directory it granted the instance (`files("stack")`) under the one it lets its root grant
/// from (`granted`), the database or its log.
const STACK_ACCOUNTS: [&str; 2] = [
    "granted/stack/accounts.sqlite3",
    "granted/stack/accounts.sqlite3-wal",
];

/// be-host's own accounts, in its data directory, the database or its log.
const HOST_ACCOUNTS: [&str; 2] = ["accounts.sqlite3", "accounts.sqlite3-wal"];

/// be-host lets its root grant the network, timers, files and the staged apps' type modules:
/// the root spawns the block stack's instance with them, adds a local account through it and
/// opens the account's organization, whose block stack the instance runs. drive's `synced`
/// waits on the stack the root reaches (`stack-state.in-step`), the instance's once it reaches
/// it, which be-host's own stack, with no workspace open, never is; and the instance keeps the
/// account in the directory be-host granted it, not in be-host's own.
#[test]
fn a_root_in_place_of_the_hosts_ui_spawns_the_block_stack_and_adds_an_account_through_it() {
    let mut host = HostTest::root(ROOT);
    host.run(&["settle"]);
    // F6: the root spawns the stack's instance, starts it, adds the account through it and
    // opens its organization.
    host.key("F6");
    // The root says, in its tree, that the instance lists the account it added, and that the
    // instance shows a session of the organization it opened.
    host.wait(&format!("{CORE_SHOWS}{STACK_ACCOUNT}"));
    host.wait(SESSION_SHOWN);
    // In step: the instance runs the organization's block stack, and be-host is settled, its
    // reasons counting the root's apps' steps and the instance's own, so closing does not race
    // the instance starting it.
    host.synced();
    let holds = |names: &[&str]| {
        names
            .iter()
            .filter_map(|name| host.data_file(name))
            .filter_map(|path| std::fs::read(path).ok())
            .any(|bytes| {
                bytes
                    .windows(STACK_ACCOUNT.len())
                    .any(|window| window == STACK_ACCOUNT.as_bytes())
            })
    };
    assert!(
        holds(&STACK_ACCOUNTS),
        "the stack's instance keeps the account the root added through it in the directory be-host granted it"
    );
    assert!(
        host.data_file(HOST_ACCOUNTS[0]).is_some(),
        "be-host keeps accounts of its own beside the granted directory"
    );
    assert!(
        !holds(&HOST_ACCOUNTS),
        "be-host's own accounts do not hold the account the root added through the instance"
    );
    host.close();
}
