use super::*;
use crate::{KeyedStore, Signal, create_binding, enter_zone};

struct List {
    _scope: Scope,
    items: KeyedStore<u32, u32>,
    name: Signal<u32>,
    shown: Rc<RefCell<Vec<(u32, u32)>>>,
}

/// A row for each item, as a `ForEach` makes them: each holds the handle to its item and shows it
/// with `name`, both through a memo.
fn list() -> List {
    let scope = Scope::new();
    let shown = Rc::new(RefCell::new(Vec::new()));
    let (items, name) = scope.run(|| {
        let items = KeyedStore::<u32, u32>::new();
        items.reconcile_owned([(1, 10), (2, 20)]);
        let name = create_signal(0);
        let shown = shown.clone();
        let rows = KeyedItems::new(move |key: u32| {
            let held = items.get(&key);
            let label = create_memo(move || (held.get(), name.get()));
            let shown = shown.clone();
            create_binding(move || shown.borrow_mut().push(label.get()));
        });
        create_binding(move || {
            rows.map(items.keys().get());
        });
        (items, name)
    });
    List {
        _scope: scope,
        items,
        name,
        shown,
    }
}

#[test]
fn a_row_that_goes_is_disposed_before_what_it_reads_through_a_memo() {
    let list = list();
    let root = Scope::new();
    let last = root.run(|| {
        let last = create_signal(2);
        create_effect(move || {
            list.items
                .reconcile_owned([(1, 10), (2, 20)].into_iter().take(last.get()));
        });
        last
    });
    list.shown.take();
    // The effect that removes the item is queued first, then the row's binding, then the list's,
    // which the removal wakes.
    root.run(|| {
        last.set(1);
        list.name.set(1);
    });
    assert_eq!(list.shown.take(), [(10, 1)]);

    root.run(|| {
        list.items.remove(&1);
        list.name.set(2);
        list.items.set(1, 11);
    });
    assert_eq!(list.shown.take(), [(11, 2)], "put back, it is the same row");
}

#[test]
fn a_row_in_another_zone_is_disposed_before_it_reads_an_item_freed_since() {
    let list = {
        let _zone = enter_zone(7);
        list()
    };
    list.shown.take();
    {
        let _zone = enter_zone(8);
        list.name.set(1);
        list.items.remove(&2);
        flush();
        assert!(list.shown.borrow().is_empty());
    }
    let _zone = enter_zone(7);
    assert_eq!(list.shown.take(), [(10, 1)]);
}
