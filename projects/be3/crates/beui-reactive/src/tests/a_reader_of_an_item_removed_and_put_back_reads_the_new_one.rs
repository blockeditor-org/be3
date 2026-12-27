use super::*;

#[test]
fn a_reader_of_an_item_removed_and_put_back_reads_the_new_one() {
    let scope = Scope::new();
    let store = OwnedKeyedStore::<u32, u32>::new();
    store.reconcile_owned([(1, 10), (2, 20)]);
    let items = *store;
    let read = scope.run(|| create_memo(move || items.try_get(&2).map(|item| item.get())));
    assert_eq!(read.get_untracked(), Some(20));

    let held = store.get(&2);
    store.remove(&2);
    assert_eq!(held.get_untracked(), 20, "a handle reads it until a flush");
    store.set(2, 21);
    assert_eq!(read.get_untracked(), Some(21), "by itself");
    flush();
    assert_eq!(held.get_untracked(), 21, "a handle is still its own");

    store.reconcile_owned([(1, 10)]);
    store.reconcile_owned([(1, 10), (2, 22)]);
    assert_eq!(read.get_untracked(), Some(22), "with the list");
    assert_eq!(held.get_untracked(), 22);

    store.remove(&2);
    flush();
    store.set(2, 23);
    assert_eq!(read.get_untracked(), Some(23), "after a flush");
    assert!(!held.is_alive(), "the signal is another then");

    store.reconcile_owned([(1, 10)]);
    assert_eq!(read.get_untracked(), None);
}
