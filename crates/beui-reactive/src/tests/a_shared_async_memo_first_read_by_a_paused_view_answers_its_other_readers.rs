use super::executor::{Answer, install, run_futures};
use super::*;
use crate::{AsyncMemo, SharedScope, create_async_memo, enter_zone};

/// An async memo several views share, built on its first read (an editor's payload of its
/// block, say). The view that reads it first is paused and in a zone of its own, and the
/// answer it asked for lands after its input changed, so it is dropped and the memo asks
/// again. Built in a `SharedScope`, that second ask waits on neither the first view's pause
/// nor its zone, and the other view reads its answer. Built under the first view's scope, it
/// would wait behind that view for good.
#[test]
fn a_shared_async_memo_first_read_by_a_paused_view_answers_its_other_readers() {
    let _root = RootScope::new();
    install();
    let input = create_signal(1_u32);
    let answers = Rc::new(RefCell::new(Vec::<Answer<u32>>::new()));
    let shared = Rc::new(SharedScope::new());
    let cache: Rc<RefCell<Option<AsyncMemo<u32>>>> = Rc::default();
    let read = {
        let (answers, cache, shared) = (answers.clone(), cache.clone(), shared.clone());
        move || {
            if let Some(memo) = *cache.borrow() {
                return memo;
            }
            let answers = answers.clone();
            let memo = shared.run(|| {
                create_async_memo(move || {
                    let input = input.get();
                    let answer = Answer::default();
                    answers.borrow_mut().push(answer.clone());
                    async move { Ok(answer.await * input) }
                })
            });
            *cache.borrow_mut() = Some(memo);
            memo
        }
    };

    let first = Scope::detached().pausable();
    first.pause();
    let memo = {
        let _zone = enter_zone(7);
        first.run(read.clone())
    };
    let seen = Rc::new(RefCell::new(Vec::new()));
    let other = Scope::detached();
    other.run({
        let seen = seen.clone();
        move || create_effect(move || seen.borrow_mut().push(read().get()))
    });
    flush();
    assert_eq!(answers.borrow().len(), 1, "the first view's read asks");

    input.set(2);
    answers.borrow()[0].give(10);
    run_futures();
    flush();
    assert_eq!(
        answers.borrow().len(),
        2,
        "the answer for the old input is dropped, and the memo asks again"
    );
    answers.borrow()[1].give(10);
    run_futures();
    flush();
    assert_eq!(memo.get_untracked(), Ok(20));
    assert_eq!(
        seen.borrow().last().cloned(),
        Some(Ok(20)),
        "the other view reads the answer"
    );
    other.dispose();
    first.dispose();
}
