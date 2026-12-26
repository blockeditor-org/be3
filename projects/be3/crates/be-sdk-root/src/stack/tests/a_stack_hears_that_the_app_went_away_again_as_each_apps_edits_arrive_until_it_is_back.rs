use std::pin::pin;
use std::task::Context;

use super::*;

/// The stack saves what it has at once, however long an app takes to send its last edits, and
/// those of each app as they come, whatever another waits for, but never takes an app in use for
/// away.
#[test]
fn a_stack_hears_that_the_app_went_away_again_as_each_apps_edits_arrive_until_it_is_back() {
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
        let arrived = Cell::new(0);
        let mut taken = 0;
        let more = async || {
            poll_fn(|_| match arrived.get() > taken {
                true => Poll::Ready(()),
                false => Poll::Pending,
            })
            .await;
            taken += 1;
            taken <= 2
        };
        let mut went = pin!(away.went(tell(), more, tell));
        let context = &mut Context::from_waker(Waker::noop());

        assert!(went.as_mut().poll(context).is_pending());
        assert_eq!(told.get(), 1, "it hears at once, whatever the apps do");
        arrived.set(1);
        assert!(went.as_mut().poll(context).is_pending());
        assert_eq!(
            told.get(),
            2,
            "it hears what one sent, whatever another does"
        );
        if back {
            away.turn();
        }
        arrived.set(3);
        assert_eq!(went.as_mut().poll(context), Poll::Ready(!back));
        assert_eq!(told.get(), if back { 2 } else { 3 }, "back: {back}");
    }
}
