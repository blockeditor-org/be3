use super::*;

/// Two apps move. One is late, so its frames go out without waiting for what they ask it for. A
/// picture that comes all the same while the frame waits for the other app shows in that frame,
/// and the next, with none left to show, waits for the one it asks for.
#[test]
fn a_picture_of_a_late_app_that_shows_in_its_own_frame_has_the_next_wait_too() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let [late, other] = ["late", "other"].map(|name| {
            let app = running(name, &[1]);
            app.show(vec![screen()]);
            draws(&app, Vec::new());
            app
        });
        let mut context = Context::from_waker(Waker::noop());
        // A frame in which each of `answers` draws, one after the other. Whether it waits until then
        // for them all, and which app stood still in it.
        let mut frame = |number: u64, answers: &[&Embedded]| {
            needs_frame(&late);
            needs_frame(&other);
            let passed = Cell::new(false);
            let deadline = std::pin::pin!(std::future::poll_fn(|_| match passed.get() {
                true => Poll::Ready(()),
                false => Poll::Pending,
            }));
            let apps = vec![late.clone(), other.clone()];
            let now = Duration::from_millis(8 * number);
            let mut frame = std::pin::pin!(frames(apps, now, deadline));
            for app in answers {
                assert!(frame.as_mut().poll(&mut context).is_pending());
                draws(app, Vec::new());
            }
            let waits = frame.as_mut().poll(&mut context).is_pending();
            passed.set(true);
            if waits {
                assert!(frame.as_mut().poll(&mut context).is_ready());
            }
            (waits, [&late, &other].map(Embedded::frame_ended))
        };
        for number in 1..=3 {
            assert!(!late.behind());
            frame(number, &[&other]);
            draws(&late, Vec::new());
        }
        assert!(late.behind());
        assert_eq!(
            frame(4, &[&other]),
            (false, [false; 2]),
            "it shows the third's"
        );
        draws(&late, Vec::new());
        assert_eq!(
            frame(5, &[&late, &other]),
            (false, [false; 2]),
            "its own too"
        );
        assert_eq!(
            frame(6, &[&other]),
            (true, [true, false]),
            "it waits for it"
        );
        assert_eq!(frame(7, &[&late, &other]), (false, [false; 2]));
    });
}
