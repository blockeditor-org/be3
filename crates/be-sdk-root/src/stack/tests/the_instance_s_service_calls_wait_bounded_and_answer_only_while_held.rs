use super::*;

/// At most `MAX_SERVICE_REQUESTS` of the instance's `services` calls wait: the next is refused
/// (`Stack::serve` answers it `Denied`). Each call's place is given back however it ends, so none
/// wait once all are done; and an answer for an instance let go of meanwhile is dropped.
#[test]
fn the_instance_s_service_calls_wait_bounded_and_answer_only_while_held() {
    let desk = Rc::new(Desk::default());
    let places: Vec<Place> = (0..be_wasm_stack_api::MAX_SERVICE_REQUESTS)
        .map(|_| Desk::take(&desk).expect("a place"))
        .collect();
    assert!(
        Desk::take(&desk).is_none(),
        "the call past the bound is refused"
    );

    let mut places = places.into_iter();
    drop(places.next());
    let again = Desk::take(&desk).expect("a call answered gives its place back");
    drop(again);
    // The rest end however they end: each drop gives its place back.
    drop(places);
    assert_eq!(desk.waiting.get(), 0, "none waits once all are done");

    let held = Rc::new(std::cell::Cell::new(0));
    let weak = Rc::downgrade(&held);
    assert!(answer_while(&weak, |held| held.set(1)));
    assert_eq!(held.get(), 1);
    drop(held);
    assert!(
        !answer_while(&weak, |_| unreachable!("no answer for one let go of")),
        "an answer for an instance let go of is dropped"
    );
}
