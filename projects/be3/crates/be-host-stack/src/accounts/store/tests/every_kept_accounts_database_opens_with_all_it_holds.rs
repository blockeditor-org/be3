use super::*;

/// `accounts.sqlite3` as the first build with it frozen wrote it, a row in each table, and after it
/// what each change of the schema since did to one, with rows of what it added (`Database::check`).
/// None is edited, and one is added as the schema changes: for a step it sets how many the database
/// then had (`PRAGMA user_version`).
pub(super) const KEPT: &[&str] = &[include_str!("accounts.sql")];

#[test]
fn every_kept_accounts_database_opens_with_all_it_holds() {
    for builds in 1..=KEPT.len() {
        opens_with_all_it_holds(&KEPT[..builds].join("\n"));
    }
}

fn opens_with_all_it_holds(kept: &str) {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    Connection::open(&path)
        .and_then(|connection| connection.execute_batch(kept))
        .expect("the kept database is made");
    let id = |last: u128| Uuid::from_u128(0x11111111_2222_4333_8444_555555555500 + last);
    let remote = SavedAccount {
        server: ServerLocation::Remote("https://blocks.example.com".to_owned()),
        id: id(1),
        email: "ada@example.com".to_owned(),
        name: "Ada".to_owned(),
        token: "the-session-token".to_owned(),
        last_organization_id: Some(id(3)),
    };
    let local = SavedAccount {
        server: ServerLocation::Local,
        id: id(2),
        email: String::new(),
        name: "On this device".to_owned(),
        token: String::new(),
        last_organization_id: None,
    };

    let store = AccountStore::open(&path).expect("this build opens it");
    let accounts = store.accounts().unwrap();
    // `assert_eq` would show no difference in a token, which `Debug` leaves out.
    assert!(accounts == [remote.clone(), local.clone()], "{accounts:?}");
    let gateway = store.gateway(&remote.server);
    assert_eq!(gateway.as_deref(), Some("the-authorization"));
    assert_eq!(store.identity(&remote).unwrap(), Some([0xa1; 32]));
    assert_eq!(store.identity(&local).unwrap(), Some([0xb2; 32]));
    let active = (remote.server.key().to_owned(), remote.id);
    assert_eq!(store.active_account().unwrap(), Some(active));
    assert_eq!(store.unclean_ends().unwrap(), 2);
    assert_eq!(store.client_id().unwrap(), id(4));
    let keys = store.push_keys().unwrap().expect("the push keys are kept");
    assert_eq!(keys, [[1; 32].as_slice(), &[0xc3; 16]].concat());
    be_lib_web_push::DeviceKeys::from_bytes(&keys).expect("the push keys read");
    let endpoint = store.push_endpoint().unwrap();
    assert_eq!(endpoint.as_deref(), Some("https://push.example.com/device"));
    // In Unix milliseconds, as `device_push` counts.
    let shown = 1_800_000_000_000;
    assert!(!store.first_showing(&[0xd4; 32], shown, shown).unwrap());

    // Which account is open is told by its bytes, as this build writes them.
    store.remove_account(&remote).unwrap();
    assert_eq!(store.active_account().unwrap(), None);
    drop(store);
    std::fs::remove_file(path).unwrap();
}
