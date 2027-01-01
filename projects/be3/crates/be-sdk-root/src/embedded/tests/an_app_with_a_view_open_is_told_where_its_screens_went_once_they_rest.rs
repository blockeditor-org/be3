use std::task::{Context, Waker};

use be_sdk_api::ViewAnchor;

use super::*;

/// What it opened goes along with its screen meanwhile, and the app keeps it within the window's
/// bounds, which it reckons from where its screens are.
#[test]
fn an_app_with_a_view_open_is_told_where_its_screens_went_once_they_rest() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        let shown_at = |top: f32| {
            let mut screens = app.state.borrow().asked.clone();
            for screen in &mut screens {
                screen.anchor_space = Some(AnchorSpace {
                    to_host: HostTransform {
                        origin: pos2(0.0, top),
                        scale: vec2(1.0, 1.0),
                    },
                    bounds: Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)),
                    insets: Default::default(),
                });
            }
            app.show(screens);
        };
        let clock = std::cell::Cell::new(Duration::ZERO);
        let pass = || {
            let mut frame = std::pin::pin!(app.frame(clock.get()));
            let _ = frame.as_mut().poll(&mut Context::from_waker(Waker::noop()));
        };
        let frame = || {
            clock.set(clock.get() + Duration::from_millis(16));
            pass();
        };
        let told = || app.state.borrow().configured;
        let wants_frames = || {
            app.unshown();
            app.wants().next.is_some()
        };
        let place = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 80.0));
        let opens = || draws_dimming(&app, ViewAnchor::Rect(place), place, 0);
        let closes = || draws(&app, Vec::new());
        shown_at(100.0);
        frame();
        opens();
        let before = told();
        assert!(!wants_frames(), "nothing moves");

        for step in 1..10 {
            frame();
            // Settled in several passes, it moves in the first.
            shown_at(100.0 - step as f32);
            pass();
            pass();
        }
        assert_eq!(told(), before, "it moves in every frame");
        assert!(wants_frames(), "the frame that shows that it rests");
        frame();
        frame();
        assert_eq!(
            told(),
            before + 1,
            "a frame went by in which it did not move"
        );
        opens();
        assert!(!wants_frames(), "it heard where they are");

        shown_at(80.0);
        frame();
        assert_eq!(told(), before + 1, "moved again right after");
        frame();
        assert_eq!(told(), before + 2);
        shown_at(75.0);
        let at_once = clock.get() + Duration::from_millis(1);
        assert!(
            app.wants().next.is_none_or(|next| next > at_once),
            "the frame it draws brings the next look"
        );
        closes();

        shown_at(70.0);
        assert!(!wants_frames(), "nothing of its is open");
        // As a menu that a timer opens does.
        opens();
        assert_eq!(told(), before + 2);
        assert!(wants_frames(), "it opened from where they were");
        frame();
        shown_at(60.0);
        frame();
        assert_eq!(told(), before + 2, "they move on");
        frame();
        assert_eq!(told(), before + 3);
        opens();

        shown_at(50.0);
        app.show(Vec::new());
        assert_eq!(told(), before + 4, "its screens went away");
        frame();
        closes();
        assert!(!wants_frames(), "nothing is left to rest");
    });
}
