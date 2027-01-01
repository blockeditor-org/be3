use super::*;

/// The first account at a server is kept with the token of its gateway, which a later run reads, and
/// with the end of its sign-in, which that run would go on with otherwise;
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
    store.set_sign_in(Some(pending())).unwrap();
    store.save_signed_in(&ada, Some("the-first")).unwrap();
    drop(store);

    let store = AccountStore::open(&path).unwrap();
    assert_eq!(store.gateway(&server).as_deref(), Some("the-first"));
    assert!(
        store.sign_in().unwrap().is_none(),
        "its sign-in ended with it"
    );
    store.set_sign_in(Some(pending())).unwrap();
    crate::accounts::tests::refuse_accounts(&path);
    assert!(store.save_signed_in(&grace, Some("the-second")).is_err());
    for store in [store, AccountStore::open(&path).unwrap()] {
        assert_eq!(store.gateway(&server).as_deref(), Some("the-first"));
        assert_eq!(store.accounts().unwrap(), [ada.clone()]);
        assert!(store.sign_in().unwrap().is_some());
    }
    std::fs::remove_file(path).unwrap();
}

fn pending() -> PendingSignIn {
    PendingSignIn {
        url: "https://blocks.example.com".to_owned(),
        authorization: None,
        code: "code".to_owned(),
        secret: "secret".to_owned(),
        interval: 5,
        until: i64::MAX,
        link: Some("link".to_owned()),
    }
}
