use super::*;

/// The test host runs the root in place of be-host's UI as be-host does
/// (be-host-tests' `a_root_in_place_of_the_hosts_ui_spawns_the_block_stack_and_adds_an_account_through_it`):
/// the root spawns the block stack's instance with the grants the host lets it give, adds a local
/// account through it and opens its organization, whose block stack the instance runs; and the
/// instance keeps the account in the directory the host granted it.
#[test]
fn a_root_in_the_test_host_spawns_the_block_stack_and_adds_an_account_through_it() {
    let (host, _) = stack_started(Setup::default());
    let stack = host.seams().directory().join("granted/stack");
    let kept = ["accounts.sqlite3", "accounts.sqlite3-wal"]
        .into_iter()
        .filter_map(|name| std::fs::read(stack.join(name)).ok())
        .any(|bytes| {
            bytes
                .windows(STACK_ACCOUNT.len())
                .any(|window| window == STACK_ACCOUNT.as_bytes())
        });
    assert!(
        kept,
        "the stack's instance keeps the account the root added through it in the directory the host granted it"
    );
}
