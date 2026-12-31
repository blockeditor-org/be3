use super::*;

/// The first account at a server is kept with the token of its gateway, which a later run reads;
/// one that can't be kept leaves the token there was, and is none of this run's either.
#[test]
fn an_account_is_kept_with_its_gateways_token_or_not_at_all() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    let server = ServerLocation::Remote("https://blocks.example.com".to_owned());
    let (ada, grace) = (
        account(server.clone(), "ada@example.com"),
        account(server.clone(), "grace@example.com"),
    );
    let store = AccountStore::open(&path).unwrap();
    store.save_account(&ada, Some("the-first")).unwrap();
    drop(store);

    let store = AccountStore::open(&path).unwrap();
    assert_eq!(store.gateway(&server).as_deref(), Some("the-first"));
    crate::accounts::tests::refuse_accounts(&path);
    assert!(store.save_account(&grace, Some("the-second")).is_err());
    for store in [store, AccountStore::open(&path).unwrap()] {
        assert_eq!(store.gateway(&server).as_deref(), Some("the-first"));
        assert_eq!(store.accounts().unwrap(), [ada.clone()]);
    }
    std::fs::remove_file(path).unwrap();
}
