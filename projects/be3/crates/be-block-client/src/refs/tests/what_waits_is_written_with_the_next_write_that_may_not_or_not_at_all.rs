use super::super::{Row, sqlite::SqliteRefs};
use super::*;

/// Rows that may wait reach the disk with the next write that may not, so what is there always
/// stood at some moment. A write of both kinds that fails writes neither, then or later, and
/// leaves what waited before it to the next.
#[test]
fn what_waits_is_written_with_the_next_write_that_may_not_or_not_at_all() {
    let path = std::env::temp_dir().join(format!("be-client-refs-{}.sqlite3", Uuid::new_v4()));
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let row = |table, key: u8| Row {
        table,
        key: vec![key],
        value: Some(vec![key]),
    };
    let refs = SqliteRefs::open(&path).unwrap();
    let on_disk = || {
        let rows = SqliteRefs::open(&path).unwrap().load(&scope).unwrap();
        rows.into_iter().map(|row| row.key[0]).collect::<Vec<_>>()
    };
    refs.write(&scope, vec![row(Table::JournalEntry, 1)])
        .unwrap();
    assert!(refs.any_waits());
    assert_eq!(on_disk(), [0_u8; 0], "it waits");

    refs.refuse(Table::Outbox, true);
    let both = |key| vec![row(Table::JournalEntry, key), row(Table::Outbox, key + 1)];
    refs.write(&scope, both(2)).unwrap_err();
    refs.refuse(Table::Outbox, false);
    assert_eq!(on_disk(), [0_u8; 0]);

    refs.write(&scope, vec![row(Table::Key, 4)]).unwrap();
    assert!(!refs.any_waits());
    let mut written = on_disk();
    written.sort_unstable();
    assert_eq!(written, [1, 4], "what waited, and not what failed");

    refs.write(&scope, vec![row(Table::JournalEntry, 5)])
        .unwrap();
    let noted = row(Table::Unnamed, 6);
    assert_eq!(refs.insert_new(&scope, &noted).unwrap(), None);
    assert!(!refs.any_waits(), "a row written only if it is new too");
    assert_eq!(refs.insert_new(&scope, &noted).unwrap(), noted.value);
    drop(refs);
    let _ = std::fs::remove_file(&path);
}
