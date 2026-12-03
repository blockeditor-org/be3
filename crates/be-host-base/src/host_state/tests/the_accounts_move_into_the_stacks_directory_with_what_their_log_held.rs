use super::*;

/// The accounts move into the stack's directory as one file holding what their log held when
/// the host last stopped, with nothing left at the old name; a second hand-over finds nothing.
#[test]
fn the_accounts_move_into_the_stacks_directory_with_what_their_log_held() {
    let directories = Directories::new();
    let local = account(ServerLocation::Local, "local@example.com");
    // A copy taken while the store is open holds what was saved in its log alone, as the files
    // a host that stopped without closing them leave.
    let path = directories.scratch.join(ACCOUNTS_FILE);
    drop(AccountStore::open(&path).unwrap());
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "journal_mode", "WAL")
        .unwrap();
    {
        let store = AccountStore::open(&path).unwrap();
        store.save_account(&local).unwrap();
        for suffix in ["", "-wal"] {
            let name = format!("{ACCOUNTS_FILE}{suffix}");
            std::fs::copy(
                directories.scratch.join(&name),
                directories.data.join(&name),
            )
            .unwrap();
        }
    }
    assert!(
        directories
            .data
            .join(format!("{ACCOUNTS_FILE}-wal"))
            .exists(),
        "the log holds the account"
    );

    let handed = hand_over_accounts(&directories.data, &directories.stack).unwrap();
    assert_eq!(handed, HandOver::Moved);
    assert_eq!(
        names(&directories.data),
        Vec::<String>::new(),
        "nothing is left at the old name"
    );
    assert_eq!(
        names(&directories.stack),
        vec![ACCOUNTS_FILE.to_owned()],
        "the one file holds every account"
    );
    let store = AccountStore::open(directories.stack.join(ACCOUNTS_FILE)).unwrap();
    assert_eq!(store.accounts().unwrap(), vec![local]);
    drop(store);

    assert_eq!(
        hand_over_accounts(&directories.data, &directories.stack).unwrap(),
        HandOver::Kept
    );
}
