use super::*;

/// A move a crash cut short is finished at the next start: a database renamed into the stack's
/// directory with its old log and shared memory left behind has them deleted, and with nothing
/// at either name there is nothing to move.
#[test]
fn a_hand_over_a_crash_cut_short_is_finished() {
    let directories = Directories::new();
    assert_eq!(
        hand_over_accounts(&directories.data, &directories.stack).unwrap(),
        HandOver::Nothing
    );

    let local = account(ServerLocation::Local, "local@example.com");
    AccountStore::open(directories.data.join(ACCOUNTS_FILE))
        .unwrap()
        .save_account(&local)
        .unwrap();
    std::fs::create_dir_all(&directories.stack).unwrap();
    std::fs::rename(
        directories.data.join(ACCOUNTS_FILE),
        directories.stack.join(ACCOUNTS_FILE),
    )
    .unwrap();
    for suffix in ["-wal", "-shm"] {
        std::fs::write(
            directories.data.join(format!("{ACCOUNTS_FILE}{suffix}")),
            b"",
        )
        .unwrap();
    }

    let handed = hand_over_accounts(&directories.data, &directories.stack).unwrap();
    assert_eq!(handed, HandOver::Kept);
    assert_eq!(
        names(&directories.data),
        Vec::<String>::new(),
        "the strays are deleted"
    );
    let store = AccountStore::open(directories.stack.join(ACCOUNTS_FILE)).unwrap();
    assert_eq!(store.accounts().unwrap(), vec![local]);
}
