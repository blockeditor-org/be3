use super::*;

/// The token of a server's gateway is the server's: whichever of its accounts is saved, again or
/// anew, or removed, and however its address is typed, it stays until the last is gone, in the store's copy as in the file.
#[test]
fn a_servers_gateway_has_one_token_whichever_account_is_kept() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    let server = ServerLocation::Remote("https://blocks.example.com".to_owned());
    let (ada, grace) = (
        account(server.clone(), "ada@example.com"),
        account(
            ServerLocation::Remote("https://Blocks.Example.com".to_owned()),
            "grace@example.com",
        ),
    );
    let store = AccountStore::open(&path).unwrap();
    let token = |store: &AccountStore| {
        let held = store.gateway(&server);
        let read = AccountKeeper::open(&path).unwrap().gateways().unwrap();
        assert_eq!(read.get("blocks.example.com").cloned(), held);
        held
    };
    store.save_account(&ada).unwrap();
    assert_eq!(token(&store), None);
    store.set_gateway(&server, "the-first").unwrap();
    store.save_account(&grace).unwrap();
    store.save_account(&ada).unwrap();
    assert_eq!(token(&store).as_deref(), Some("the-first"));
    store.set_gateway(&server, "the-second").unwrap();
    store.remove_account(&ada).unwrap();
    assert_eq!(token(&store).as_deref(), Some("the-second"));
    store.remove_account(&grace).unwrap();
    store.save_account(&ada).unwrap();
    assert_eq!(token(&store), None);
    drop(store);
    std::fs::remove_file(path).unwrap();
}
