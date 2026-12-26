use super::*;

/// How a frame ends that waits for `app`, which does not answer by its deadline.
fn missed(app: &Embedded) -> Answers {
    let mut context = Context::from_waker(Waker::noop());
    let deadline = std::pin::pin!(std::future::ready(()));
    let frame = std::pin::pin!(frames(vec![app.clone()], Duration::ZERO, deadline));
    match frame.poll(&mut context) {
        Poll::Ready(answers) => answers,
        Poll::Pending => panic!("the frame went past its deadline"),
    }
}

/// The performance report counts the frames that show an app late. One that has yet to show its
/// first picture, or shows no screen, shows nothing late, and one that drew in time neither.
#[test]
fn a_frame_goes_without_the_picture_only_of_an_app_that_shows_something() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let slow = running("slow", &[1]);
        slow.show(vec![screen()]);
        assert_eq!(missed(&slow), Answers::Late { picture: false }, "it opens");
        draws(&slow, Vec::new());
        slow.show(vec![ScreenRequest {
            docked: true,
            ..screen()
        }]);
        assert_eq!(missed(&slow), Answers::Late { picture: true });
        draws(&slow, Vec::new());
        assert_eq!(missed(&slow), Answers::InTime, "nothing is asked of it");

        let screenless = running("screenless", &[]);
        assert_eq!(missed(&screenless), Answers::Late { picture: false });
    });
}
