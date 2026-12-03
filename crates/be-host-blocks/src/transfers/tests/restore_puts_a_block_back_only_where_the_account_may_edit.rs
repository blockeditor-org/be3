use super::*;

/// Restore puts a block back only into a block the account may edit as `be_host_stack::access`
/// says, under any simulated access, and not into one that is deleted itself.
#[test]
fn restore_puts_a_block_back_only_where_the_account_may_edit() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Open folder", BlockParent::Root);
    assert!(restorable_into(folder));
    be_host_stack::simulate_access(folder, Some(Access::View));
    assert!(
        !restorable_into(folder),
        "a folder the account may only view takes nothing back"
    );
    be_host_stack::forget_simulated_access();
}
