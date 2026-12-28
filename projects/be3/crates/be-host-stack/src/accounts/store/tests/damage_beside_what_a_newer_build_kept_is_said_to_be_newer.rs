use super::*;

/// Whichever is read first, so nobody is asked to delete what an update of the app reads.
#[test]
fn damage_beside_what_a_newer_build_kept_is_said_to_be_newer() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    let store = || AccountStore::open(&path);
    drop(store().unwrap());
    let database = be_lib_sqlite_schema::open(&path).unwrap();
    // Cut short, and in a form this build does not know.
    let (damaged, newer) = (vec![0x07_u8], vec![0xff_u8]);
    let keep = |key: &str, value: &Vec<u8>| {
        database
            .execute(
                "INSERT OR REPLACE INTO account_settings VALUES (?1, ?2)",
                params![key, value],
            )
            .unwrap();
    };
    keep(ACTIVE, &damaged);
    assert!(
        store()
            .unwrap()
            .active_account()
            .unwrap_err()
            .is_unreadable()
    );

    let organization = organization_key(&account(ServerLocation::Local, "dev"));
    for key in [CLIENT, &organization] {
        keep(key, &newer);
        assert!(store().unwrap().active_account().unwrap_err().is_newer());
        keep(key, &damaged);
    }

    keep(CLIENT, &newer);
    database
        .execute(
            "INSERT INTO identity_secrets VALUES ('', ?1, x'07')",
            [Uuid::nil().to_string()],
        )
        .unwrap();
    let Err(error) = store() else {
        panic!("a secret cut short was read");
    };
    assert!(error.is_newer(), "{error}");
    drop(database);
    std::fs::remove_file(path).unwrap();
}
