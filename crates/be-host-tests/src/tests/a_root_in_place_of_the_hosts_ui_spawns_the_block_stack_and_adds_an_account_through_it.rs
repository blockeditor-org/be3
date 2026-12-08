use be_sdk_root_testing::STACK_ACCOUNT;

use super::*;

/// The root built on be-sdk-root (crates/be-sdk-root-testing), staged as an app.
const ROOT: &str = "be3.root-testing";

/// Where be-host keeps the accounts of the block stack's instance its root spawned: the
/// directory it granted the instance (`files("stack")`) under the one it lets its root grant
/// from (`granted`).
const STACK_ACCOUNTS: [&str; 2] = [
    "granted/stack/accounts.sqlite3",
    "granted/stack/accounts.sqlite3-wal",
];

/// be-host lets its root grant the network, timers, files and the staged apps' type modules:
/// the root spawns the block stack's instance with them, and the local account it adds through
/// it the instance keeps in the directory be-host granted it, not in be-host's own.
#[test]
fn a_root_in_place_of_the_hosts_ui_spawns_the_block_stack_and_adds_an_account_through_it() {
    let mut host = HostTest::root(ROOT);
    host.run(&["settle"]);
    // F6: the root spawns the stack's instance, starts it and adds the account through it.
    host.key("F6");
    let kept = |host: &HostTest| {
        STACK_ACCOUNTS
            .iter()
            .filter_map(|name| host.data_file(name))
            .filter_map(|path| std::fs::read(path).ok())
            .any(|bytes| {
                bytes
                    .windows(STACK_ACCOUNT.len())
                    .any(|window| window == STACK_ACCOUNT.as_bytes())
            })
    };
    // A wall-clock bound, not a clock the test reads: the stack runs in real time, and each
    // settle waits for the host and the root's apps to be idle.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !kept(&host) {
        assert!(
            std::time::Instant::now() < deadline,
            "the stack's instance keeps the account the root added through it in the directory be-host granted it"
        );
        host.run(&["settle"]);
    }
    host.close();
}
