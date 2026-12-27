use super::executor::{Answer, install, run_futures};
use super::*;
use crate::{Pending, create_async_memo, create_trigger, provide_handed_on};

#[test]
fn a_row_handed_on_shows_no_answer_of_its_last_item() {
    let _root = RootScope::new();
    install();
    let handed = create_trigger();
    provide_handed_on(handed);
    let id = create_signal(1_u32);
    let asked = Rc::new(RefCell::new(Vec::<Answer<u32>>::new()));
    let made = asked.clone();
    let memo = create_async_memo(move || {
        // Of an even one the answer is there at once.
        let known = id.get().is_multiple_of(2).then(|| id.get());
        let answer = Answer::default();
        made.borrow_mut().push(answer.clone());
        async move {
            match known {
                Some(id) => Ok(id),
                None => Ok(answer.await),
            }
        }
    });
    let hand = |to: u32| {
        id.set(to);
        flush();
        handed.notify();
        flush();
    };
    asked.borrow()[0].give(1);
    run_futures();
    assert_eq!(memo.get_untracked(), Ok(1));

    hand(3);
    assert_eq!(memo.get_untracked(), Err(Pending::Loading));
    asked.borrow()[1].give(3);
    run_futures();
    assert_eq!(memo.get_untracked(), Ok(3));

    hand(4);
    assert_eq!(memo.get_untracked(), Ok(4), "one there at once stays");
}
