use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};

use super::*;

/// Two runs in a row that end mid-work with an account open, however they end (a panic, a kill,
/// the power lost), start the next on the account list rather than open the account a third time;
/// one alone, as when the system ends an app that is loading, opens it again.
#[test]
fn two_runs_in_a_row_ended_mid_work_start_on_the_account_list() {
    let dir = std::env::temp_dir().join(format!("be-host-core-ends-{}", Uuid::new_v4()));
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
    let accounts = store();
    accounts
        .save_account(&account)
        .expect("the account is kept");
    accounts
        .set_active_account(&account)
        .expect("it is the active account");
    drop(accounts);
    // A run that says in turn whether it is settled, then ends without a word.
    let run = |settled: &[bool]| {
        let mut state = StackState::open(store(), false).expect("the stack's state opens");
        for settled in settled {
            state.keep_clean_mark(*settled);
        }
        state.signed_in
    };

    // Ended while it was settled, however often.
    for _ in 0..3 {
        assert!(run(&[false, true]));
    }
    // One ended as it loads, then one that settled.
    assert!(run(&[]));
    assert!(run(&[true]));
    // One ended as it loads and the next with work again after it had settled.
    assert!(run(&[]));
    assert!(run(&[true, false]));
    assert!(!run(&[]), "two runs in a row ended mid-work");
    assert!(!run(&[]), "the account is no longer the open one");

    // Opened by the person, it has as many tries again.
    store()
        .set_active_account(&account)
        .expect("it is the active account");
    assert!(run(&[]));
    assert!(run(&[]));
    assert!(!run(&[]));
    let _ = std::fs::remove_dir_all(&dir);
}
