use super::*;

/// A stack directory that holds accounts already keeps them, and the database at the old name
/// is left as it is, its log and all.
#[test]
fn a_stack_directory_holding_accounts_keeps_them() {
    let directories = Directories::new();
    let kept = account(ServerLocation::Local, "kept@example.com");
    let left = account(ServerLocation::Local, "left@example.com");
    std::fs::create_dir_all(&directories.stack).unwrap();
    AccountStore::open(directories.stack.join(ACCOUNTS_FILE))
        .unwrap()
        .save_account(&kept)
        .unwrap();
    AccountStore::open(directories.data.join(ACCOUNTS_FILE))
        .unwrap()
        .save_account(&left)
        .unwrap();
    std::fs::write(directories.data.join(format!("{ACCOUNTS_FILE}-shm")), b"").unwrap();
    let before = names(&directories.data);

    let handed = hand_over_accounts(&directories.data, &directories.stack).unwrap();
    assert_eq!(handed, HandOver::Kept);
    assert_eq!(
        names(&directories.data),
        before,
        "the old name is left as it is"
    );
    let store = AccountStore::open(directories.stack.join(ACCOUNTS_FILE)).unwrap();
    assert_eq!(store.accounts().unwrap(), vec![kept]);
    drop(store);
    let store = AccountStore::open(directories.data.join(ACCOUNTS_FILE)).unwrap();
    assert_eq!(store.accounts().unwrap(), vec![left]);
}
