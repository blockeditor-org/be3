use super::*;

thread_local! {
    static SETTLING: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

fn settle() {
    if let Some(run) = SETTLING.take() {
        run();
    }
}

#[test]
fn an_event_goes_to_who_hears_it_once_what_came_before_it_is_taken_in() {
    let (events, heard) = (Rc::new(Events::default()), Heard::default());
    let before = events.on(note(&heard, 'a'));
    let after: Rc<RefCell<Option<Subscription>>> = Rc::default();
    SETTLING.set(Some(Box::new({
        let (events, heard, after) = (Rc::clone(&events), Rc::clone(&heard), Rc::clone(&after));
        move || {
            drop(before);
            after.replace(Some(events.on(note(&heard, 'b'))));
        }
    })));

    events.came(1);
    events.tell(settle);
    assert_eq!(heard.take(), [('b', 1)]);
}
