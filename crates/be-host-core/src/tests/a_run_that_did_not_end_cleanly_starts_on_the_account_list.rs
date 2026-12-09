use be_host_base::host_state::{AccountStore, SavedAccount, ServerLocation};

use super::*;

/// A run with an account open that ends without a clean exit (a panic, a kill, the power lost)
/// starts the next on the account list rather than open the account again; one that ended
/// cleanly opens it again.
#[test]
fn a_run_that_did_not_end_cleanly_starts_on_the_account_list() {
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
    {
        let accounts = store();
        accounts
            .save_account(&account)
            .expect("the account is kept");
        accounts
            .set_active_account(&account)
            .expect("it is the active account");
    }

    // The run that opened it ended without a word.
    let started = StackState::open(store()).expect("the stack's state opens");
    assert!(
        !started.signed_in,
        "a run that did not end cleanly starts on the account list"
    );
    drop(started);

    // The next run picks the account again (`set_active_account`) and ends cleanly.
    {
        let accounts = store();
        accounts
            .set_active_account(&account)
            .expect("it is the active account");
    }
    {
        let accounts = store();
        accounts.mark_clean().expect("the clean end is kept");
    }
    let running = StackState::open(store()).expect("the stack's state opens");
    assert!(
        running.signed_in,
        "a run that ended cleanly opens the account again"
    );
    assert_eq!(running.account.id, account.id);
    running.ended_cleanly();
    drop(running);
    let next = StackState::open(store()).expect("the stack's state opens");
    assert!(next.signed_in, "and again after this one ended cleanly");
    drop(next);

    // That run did not end cleanly: the next starts on the list again.
    let after = StackState::open(store()).expect("the stack's state opens");
    assert!(!after.signed_in, "the run it opened never ended cleanly");
    let _ = std::fs::remove_dir_all(&dir);
}
