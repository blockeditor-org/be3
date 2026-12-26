use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};

use super::*;

/// A run with an account open that ends mid-work, however it ends (a panic, a kill, the power
/// lost), starts the next on the account list rather than open the account again; one that ends
/// while settled with nothing unsaved (`keep_clean_mark`), as a closed browser tab ends, opens it
/// again.
#[test]
fn a_run_ended_mid_work_starts_on_the_account_list() {
    let dir = std::env::temp_dir().join(format!("be-host-core-clean-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("the directory is made");
    let path = dir.join("accounts.sqlite3");
    let store = || AccountStore::open(&path).expect("the accounts open");
    let account = SavedAccount {
        server: ServerLocation::Local,
        id: Uuid::new_v4(),
        email: "ada@example.com".to_owned(),
        name: "Ada".to_owned(),
        token: String::new(),
        last_organization_id: None,
        authorization: None,
    };
    // A run before ended settled with the account open.
    let ended_settled = || {
        let accounts = store();
        accounts
            .save_account(&account)
            .expect("the account is kept");
        accounts
            .set_active_account(&account)
            .expect("it is the active account");
        accounts.mark_clean().expect("the clean end is kept");
    };

    // Opened, the account is marked running: the run ends before it settled.
    ended_settled();
    let started = StackState::open(store(), false).expect("the stack's state opens");
    assert!(
        started.signed_in,
        "a run that ended settled opens the account"
    );
    drop(started);
    let after = StackState::open(store(), false).expect("the stack's state opens");
    assert!(
        !after.signed_in,
        "a run that ended mid-work starts on the account list"
    );
    drop(after);

    // This run works, settles with nothing unsaved, then ends without a word.
    ended_settled();
    let mut settled = StackState::open(store(), false).expect("the stack's state opens");
    settled.keep_clean_mark(false);
    settled.keep_clean_mark(true);
    drop(settled);
    let reopened = StackState::open(store(), false).expect("the stack's state opens");
    assert!(
        reopened.signed_in,
        "a run that ended while settled opens the account again"
    );
    assert_eq!(reopened.account.id, account.id);
    drop(reopened);

    // This one settles, then has work again as it ends.
    let mut working = StackState::open(store(), false).expect("the stack's state opens");
    working.keep_clean_mark(true);
    working.keep_clean_mark(false);
    drop(working);
    let next = StackState::open(store(), false).expect("the stack's state opens");
    assert!(!next.signed_in, "the run had work again as it ended");
    let _ = std::fs::remove_dir_all(&dir);
}
