use super::*;

/// Never a server at whatever the row says, which the person would be told is not reached.
#[test]
fn an_account_whose_server_is_no_address_is_told_unreadable() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    for key in ["LOCAL", "blocks.example.com", "https://", "file://a"] {
        let keeper = AccountKeeper::open(&path).unwrap();
        let saved = account(ServerLocation::Remote(key.to_owned()), "ada@example.com");
        keeper
            .keep(&AccountWrite::SaveAccount(saved.clone(), None))
            .unwrap();
        let error = keeper.read().expect_err(key);
        assert!(error.is_unreadable(), "{key}: {error}");
        keeper.keep(&AccountWrite::RemoveAccount(saved)).unwrap();
    }
    std::fs::remove_file(path).unwrap();
}
