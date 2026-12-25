use std::pin::pin;
use std::task::Context;

use super::*;

/// The stack saves what it has at once, however long an app takes to send its last edits, and
/// those once they came, but never takes an app in use for away.
#[test]
fn a_stack_hears_again_that_the_app_went_away_once_its_apps_edits_arrived_unless_it_is_back() {
    for back in [false, true] {
        let away = Away::default();
        let told = Rc::new(Cell::new(0));
        let tell = || -> Answer<()> {
            let told = Rc::clone(&told);
            Box::pin(async move {
                told.set(told.get() + 1);
                Ok(())
            })
        };
        let arrived = Cell::new(false);
        let put_away = poll_fn(|_| match arrived.get() {
            true => Poll::Ready(()),
            false => Poll::Pending,
        });
        let mut went = pin!(away.went(tell(), put_away, tell));
        let context = &mut Context::from_waker(Waker::noop());

        assert!(went.as_mut().poll(context).is_pending());
        assert_eq!(told.get(), 1, "it hears at once, whatever the apps do");
        if back {
            away.turn();
        }
        arrived.set(true);
        assert!(went.as_mut().poll(context).is_ready());
        assert_eq!(told.get(), if back { 1 } else { 2 }, "back: {back}");
    }
}
