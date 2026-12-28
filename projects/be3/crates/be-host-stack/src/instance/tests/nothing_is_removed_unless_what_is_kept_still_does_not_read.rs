use super::*;

/// What the person agreed to remove goes only while it is still what does not read: a disk that is
/// full, a database that is busy, accounts that open by now, or a newer build's remove nothing.
#[test]
fn nothing_is_removed_unless_what_is_kept_still_does_not_read() {
    let directory = std::env::temp_dir().join(format!("be3-test-clear-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).expect("a directory");
    std::fs::write(directory.join("accounts.sqlite3"), b"kept").expect("a file");
    let left = || std::fs::read_dir(&directory).expect("it is there").count();
    let failed = |why| {
        Some(OpeningFailure {
            why,
            detail: String::new(),
            tries: None,
        })
    };
    let unreadable = || failed(NotOpened::Unreadable(Keeps::Accounts));
    for (unread, again) in [
        (None, unreadable()),
        (failed(NotOpened::Other), unreadable()),
        (unreadable(), None),
        (unreadable(), failed(NotOpened::Newer(Keeps::Accounts))),
        (failed(NotOpened::Newer(Keeps::Accounts)), unreadable()),
        (unreadable(), failed(NotOpened::Other)),
        (
            unreadable(),
            failed(NotOpened::Unreadable(Keeps::Organizations)),
        ),
    ] {
        clear_unreadable(&directory, Keeps::Accounts, unread, || again).expect("nothing to do");
        assert_eq!(left(), 1);
    }
    clear_unreadable(&directory, Keeps::Accounts, unreadable(), unreadable).expect("it clears");
    assert_eq!(left(), 0);
    let _ = std::fs::remove_dir(&directory);
}
