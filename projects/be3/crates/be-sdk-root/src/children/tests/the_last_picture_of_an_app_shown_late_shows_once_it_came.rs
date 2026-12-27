use super::*;

/// What moved comes to rest: the picture its last frame let go of brings one more frame, which shows
/// it and asks for nothing, and none after.
#[test]
fn the_last_picture_of_an_app_shown_late_shows_once_it_came() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("slow", &[1]);
        app.show(vec![screen()]);
        draws(&app, Vec::new());
        let mut context = Context::from_waker(Waker::noop());
        // A frame whose deadline passes at once, after the picture before came.
        let mut frame = |number: u64| {
            let deadline = std::pin::pin!(std::future::ready(()));
            let now = Duration::from_millis(8 * number);
            let frame = std::pin::pin!(frames(vec![app.clone()], now, deadline));
            match frame.poll(&mut context) {
                Poll::Ready(answers) => answers,
                Poll::Pending => panic!("the frame went past its deadline"),
            }
        };
        for number in 1..=6 {
            needs_frame(&app);
            frame(number);
            assert!(app.wants().owed, "its picture is under way");
            if number < 6 {
                draws(&app, Vec::new());
            }
        }
        assert!(app.behind());

        let asked = asked_frames(&app);
        draws(&app, Vec::new());
        assert!(!app.wants().owed, "it came");
        assert_eq!(frame(7), Answers::InTime);
        assert_eq!(frame(8), Answers::InTime);
        assert_eq!(asked_frames(&app), asked, "neither asked for another");
        assert_eq!(app.wants().next, None);
        assert!(!app.behind());
    });
}
