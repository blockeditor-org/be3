use super::*;

#[test]
fn a_keyed_store_frees_the_signals_of_keys_that_are_gone() {
    let before = crate::arena::live_values();
    let store = OwnedKeyedStore::<u32, u32>::new();
    store.reconcile_owned([(1, 10), (2, 20), (3, 30)]);
    assert_eq!(crate::arena::live_values(), before + 5);
    let gone = store.get(&2);
    store.reconcile_owned([(1, 10), (3, 30)]);
    assert_eq!(gone.get_untracked(), 20, "a handle reads it until a flush");
    flush();
    assert_eq!(crate::arena::live_values(), before + 4);
    assert!(!gone.is_alive());
    drop(store);
    assert_eq!(
        crate::arena::live_values(),
        before,
        "dropping the store frees the rest"
    );
}
