use super::*;

#[test]
fn a_keyed_store_changed_at_many_places_reads_each_item_once() {
    let scope = Scope::new();
    let store = OwnedKeyedStore::<u32, u32>::new();
    let calls = Rc::new(Cell::new(0));
    let sorted = scope.run(|| {
        let calls = calls.clone();
        store.sorted_by_key(move |_, value| {
            calls.set(calls.get() + 1);
            *value
        })
    });
    store.reconcile_owned((0..1000).map(|key| (key, key * 7 % 1000)));
    let sorted = move || {
        sorted.with_untracked(|sorted| sorted.iter().map(|item| item.key).collect::<Vec<u32>>())
    };
    let ordered = || {
        let mut keys = store.keys().get_untracked();
        keys.sort_by_key(|key| store.get(key).get_untracked());
        keys
    };
    assert_eq!(sorted(), ordered(), "read at once, no flush");
    assert!(calls.get() < 1100, "{} reads", calls.get());

    calls.set(0);
    store.batch(|| {
        store.remove(&3);
        store.set(5, 2000);
    });
    assert_eq!(sorted(), ordered());
    assert_eq!(calls.get(), 1, "a few changes are taken in one by one");

    let mut keys = store.keys().get_untracked();
    keys.remove(500);
    keys.swap(10, 900);
    calls.set(0);
    store.arrange(keys.clone());
    assert_eq!(store.keys().get_untracked(), keys);
    assert_eq!(sorted(), ordered());
    assert_eq!(calls.get(), 0, "an order reads no item");
}
