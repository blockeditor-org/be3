use super::*;

#[test]
fn what_is_kept_for_the_root_persists_across_reopen() {
    let path = std::env::temp_dir().join(format!("be-host-state-{}.sqlite3", Uuid::new_v4()));
    let content = vec![4, 5, 6, 0, 255];
    {
        let store = HostStateStore::open(&path).unwrap();
        assert_eq!(store.kept(Kept::Displays), None);
        store.keep(Kept::Displays, content.clone()).unwrap();
        store.keep(Kept::Displays, content[1..].to_vec()).unwrap();
        store.keep(Kept::Root, content.clone()).unwrap();
        assert_eq!(store.kept(Kept::Input), None, "each is kept apart");
    }
    let store = HostStateStore::open(&path).unwrap();
    assert_eq!(store.kept(Kept::Displays), Some(content[1..].to_vec()));
    assert_eq!(store.kept(Kept::Root), Some(content));
    drop(store);
    std::fs::remove_file(path).unwrap();
}
