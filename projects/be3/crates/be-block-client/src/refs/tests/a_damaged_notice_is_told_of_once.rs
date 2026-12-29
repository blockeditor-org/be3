use super::*;

/// An announcement not sent yet is nowhere else: a damaged one stays until it is told of.
#[test]
fn a_damaged_notice_is_told_of_once() {
    let db = RefsDb::memory();
    let scope = Scope {
        server: "server".to_owned(),
        account: Uuid::new_v4(),
        organization: Uuid::new_v4(),
    };
    let key = AnnouncementKey {
        block: Uuid::new_v4(),
        key: "said".to_owned(),
    };
    let damaged = Row {
        table: Table::Announcement,
        key: row_key(&key),
        value: Some(Vec::new()),
    };
    db.backend.write(&scope, vec![damaged.clone()]).unwrap();
    for _ in 0..2 {
        db.scope(scope.clone()).unwrap();
        assert_eq!(db.backend.load(&scope).unwrap(), [damaged.clone()]);
    }
    let refs = db.scope(scope.clone()).unwrap();
    assert!(refs.holds_unsent_notices());
    refs.let_unsent_notices_go().unwrap();
    assert!(!refs.holds_unsent_notices());
    assert!(db.backend.load(&scope).unwrap().is_empty());
}
