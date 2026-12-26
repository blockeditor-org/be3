use be_host_stack::accounts::{AccountStore, Keys, SavedAccount, ServerLocation};

use super::*;

/// A new account the dev workspace opens on a server shows its phrase to write down when a
/// person signed it in through the browser, as a link to a page may name the dev workspace too;
/// one a token signed in, which nobody watches, saves it at once.
#[test]
fn a_dev_workspace_shows_a_new_accounts_phrase_unless_a_token_signed_it_in() {
    // Nothing listens there: what it asks of the server fails, after what is asked here.
    let url = "http://127.0.0.1:1".to_owned();
    let opened = |token: Option<&str>| {
        let dir = std::env::temp_dir().join(format!("be-host-core-phrase-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("the directory is made");
        let store = AccountStore::open(&dir.join("accounts.sqlite3")).expect("the accounts open");
        let mut state = StackState::open(store, false).expect("the stack's state opens");
        state.open_dev_workspace(Some(url.clone()), token.map(str::to_owned));
        let account = SavedAccount {
            server: ServerLocation::Remote(url.clone()),
            id: Uuid::new_v4(),
            email: "ada@example.com".to_owned(),
            name: "Ada".to_owned(),
            token: token.unwrap_or("the browser's").to_owned(),
            last_organization_id: None,
            authorization: None,
        };
        let keys = Keys {
            account: account.id,
            ..Keys::default()
        };
        let asked = (url.clone(), account.id);
        state.switch_account(account);
        state.organization_answered(Ok(OrganizationResult::Loaded(Vec::new(), keys, asked)));
        let _ = std::fs::remove_dir_all(&dir);
        state.keys.recovery_view()
    };
    let browser = opened(None);
    assert_eq!(browser.words, 12, "the phrase is there to write down");
    assert!(!browser.busy, "and is not saved until its words are typed");
    assert!(opened(Some("a token")).busy, "saved without asking");
}
