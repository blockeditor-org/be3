use super::*;

/// How a frame for `now` ends that waits for `app`, which does not answer by its deadline, and
/// whether the app stood still in it.
fn missed(app: &Embedded, now: u64) -> (Answers, bool) {
    let mut context = Context::from_waker(Waker::noop());
    let deadline = std::pin::pin!(std::future::ready(()));
    let now = Duration::from_millis(now);
    let frame = std::pin::pin!(frames(vec![app.clone()], now, deadline));
    match frame.poll(&mut context) {
        Poll::Ready(answers) => (answers, app.frame_ended()),
        Poll::Pending => panic!("the frame went past its deadline"),
    }
}

/// The performance report counts the frames an app stood still in. One that has yet to show its
/// first picture, or shows no screen, stands still in none, and one that drew in time neither.
#[test]
fn a_frame_goes_without_the_picture_only_of_an_app_that_shows_something() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let slow = running("slow", &[1]);
        slow.show(vec![screen()]);
        assert_eq!(missed(&slow, 1), (Answers::Late, false), "it opens");
        draws(&slow, Vec::new());
        slow.show(vec![ScreenRequest {
            docked: true,
            ..screen()
        }]);
        assert_eq!(missed(&slow, 2), (Answers::Late, false), "its first shows");
        assert_eq!(missed(&slow, 3), (Answers::Late, true), "still due");
        draws(&slow, Vec::new());
        assert_eq!(missed(&slow, 4), (Answers::InTime, false));

        let screenless = running("screenless", &[]);
        assert_eq!(missed(&screenless, 5), (Answers::Late, false));
    });
}
