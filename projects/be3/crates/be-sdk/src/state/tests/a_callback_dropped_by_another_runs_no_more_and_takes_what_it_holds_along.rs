use super::*;

#[test]
fn a_callback_dropped_by_another_runs_no_more_and_takes_what_it_holds_along() {
    let callbacks = Callbacks::<u8, dyn Fn()>::default();
    let (ran, held) = (Rc::<Cell<u32>>::default(), Rc::<Cell<_>>::default());
    let count = |by: u32| {
        let ran = Rc::clone(&ran);
        move || ran.set(ran.get() + by)
    };
    let dropped = Rc::clone(&held);
    let _first = callbacks.add(1, Rc::new(move || drop(dropped.take())));
    let inner = callbacks.add(1, Rc::new(count(1)));
    let run = count(10);
    let outer = callbacks.add(
        1,
        Rc::new(move || {
            let _held = &inner;
            run();
        }),
    );
    held.set(Some(outer));
    let _last = callbacks.add(1, Rc::new(count(100)));

    for run in callbacks.of(&[1]) {
        run();
    }
    assert_eq!(ran.get(), 100, "neither the dropped one nor what it held");
}
