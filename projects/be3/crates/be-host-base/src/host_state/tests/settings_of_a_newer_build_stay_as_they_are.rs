use super::*;

#[test]
fn settings_of_a_newer_build_stay_as_they_are() {
    let path = std::env::temp_dir().join(format!("be3-host-state-{}.sqlite3", Uuid::new_v4()));
    drop(kept::Keeper::open(&path).unwrap());
    let database = be_lib_sqlite_schema::open(&path).unwrap();
    database.pragma_update(None, "user_version", 99).unwrap();
    drop(database);
    let left = std::fs::read(&path).unwrap();

    kept::Keeper::open(&path).expect("the host starts without them");
    assert_eq!(std::fs::read(&path).unwrap(), left);
    be_lib_sqlite_schema::delete(&path).unwrap();
}
