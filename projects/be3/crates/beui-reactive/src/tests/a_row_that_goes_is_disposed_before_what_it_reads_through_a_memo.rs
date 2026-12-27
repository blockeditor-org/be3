use super::*;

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
