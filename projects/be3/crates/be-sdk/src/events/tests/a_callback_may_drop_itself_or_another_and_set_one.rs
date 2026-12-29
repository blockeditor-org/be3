use super::*;

#[test]
fn a_callback_may_drop_itself_or_another_and_set_one() {
    let (events, heard) = (Rc::new(Events::default()), Heard::default());
    let held: Rc<RefCell<Vec<Subscription>>> = Rc::default();
    let run = {
        let (events, heard, held) = (Rc::clone(&events), Rc::clone(&heard), Rc::clone(&held));
        let first = note(&heard, 'a');
        move |event| {
            first(event);
            if event == 1 {
                let gone = std::mem::take(&mut *held.borrow_mut());
                let third = events.on(note(&heard, 'c'));
                held.borrow_mut().push(third);
                drop(gone);
            }
        }
    };
    let subscriptions = [events.on(run), events.on(note(&heard, 'b'))];
    held.borrow_mut().extend(subscriptions);

    events.came(1);
    events.came(2);
    events.tell(|| {});
    assert_eq!(
        heard.take(),
        [('a', 1), ('c', 2)],
        "those dropped hear no more, and one set hears the event after"
    );
}
