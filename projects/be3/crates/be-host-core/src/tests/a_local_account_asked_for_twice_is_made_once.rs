use be_wasm_stack_api::NewAccount;

use super::*;

/// A second press before the page went asks for the same account, not another.
#[test]
fn a_local_account_asked_for_twice_is_made_once() {
    let store = AccountStore::open(":memory:").expect("the accounts open");
    let mut stack = StackState::open(store, false).expect("the stack's state opens");
    for _ in 0..2 {
        stack.core_command(CoreCommand::AddAccount(NewAccount::Local));
    }
    assert!(stack.signed_in);
    assert_eq!(stack.book.accounts().len(), 1);
}
