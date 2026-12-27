use be_lib_geometry::vec2;
use be_lib_ui_types::input::{Input, Pen, PenPhase, PointerButton};

use super::*;

/// An app that moves and whose pictures all come as the next frame is under way: each frame shows
/// one and asks for the next. Once some came too late, it goes out without waiting for that.
#[test]
fn a_frame_asks_for_the_next_picture_once_the_late_one_before_came() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("slow", &[1]);
        app.show(vec![screen()]);
        draws(&app, Vec::new());
        app.show(vec![ScreenRequest {
            docked: true,
            ..screen()
        }]);
        let asked = || asked_frames(&app);
        let mut context = Context::from_waker(Waker::noop());
        // Each frame: the picture before comes, then the deadline passes.
        let mut frame = |number: u64| {
            let now = Duration::from_millis(8 * number);
            let before = asked();
            needs_frame(&app);
            let passed = Cell::new(false);
            let deadline = std::pin::pin!(std::future::poll_fn(|_| match passed.get() {
                true => Poll::Ready(()),
                false => Poll::Pending,
            }));
            let mut frame = std::pin::pin!(frames(vec![app.clone()], now, deadline));
            assert!(frame.as_mut().poll(&mut context).is_pending());
            if asked() == before {
                draws(&app, Vec::new());
            }
            passed.set(true);
            match frame.as_mut().poll(&mut context) {
                Poll::Ready(answers) => (answers, asked() - before),
                Poll::Pending => panic!("the frame went past its deadline"),
            }
        };
        for number in 1..=3 {
            assert!(!app.behind());
            assert_eq!(frame(number), (Answers::Late, 1));
        }
        for number in 4..=8 {
            assert!(app.behind());
            assert_eq!(frame(number), (Answers::InTime, 1));
        }
        app.input(
            1,
            Input::Pen {
                phase: PenPhase::Down(PointerButton::Primary),
                pos: pos2(5.0, 5.0),
                pen: Pen {
                    pressure: 0.5,
                    tilt: vec2(0.0, 0.0),
                    eraser: false,
                },
            },
            None,
            None,
        );
        assert_eq!(frame(9), (Answers::Late, 1), "a pen draws");
    });
}
