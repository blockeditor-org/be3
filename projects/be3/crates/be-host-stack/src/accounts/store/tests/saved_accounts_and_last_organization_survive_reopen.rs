use super::*;

#[test]
fn saved_accounts_and_last_organization_survive_reopen() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    let mut local = account(ServerLocation::Local, "local@example.com");
    let remote = account(
        ServerLocation::Remote("https://blocks.example.com".into()),
        "remote@example.com",
    );
    let organization_id = Uuid::new_v4();
    {
        let store = AccountStore::open(&path).unwrap();
        store.save_account(&local, None).unwrap();
        store.save_account(&remote, None).unwrap();
        store
            .set_last_organization(&local, Some(organization_id))
            .unwrap();
    }
    local.last_organization_id = Some(organization_id);
    let store = AccountStore::open(&path).unwrap();
    let accounts = store.accounts().unwrap();
    assert!(accounts.contains(&local));
    assert!(accounts.contains(&remote));
    drop(store);
    std::fs::remove_file(path).unwrap();
}
