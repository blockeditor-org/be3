use super::*;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::Setup;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::Runner;
use beui_runner::renderer::Loaded;
use std::cell::Cell;

struct Nowhere;

impl PlatformHandle for Nowhere {}

/// Animates, and closes a few frames after it was asked to, or raises its window to ask.
struct Saving {
    frames: Rc<Cell<u32>>,
    asks: Rc<Cell<bool>>,
    closes_in: Option<u32>,
}

impl Program for Saving {
    fn update(&mut self, context: &Context, _rect: Rect) {
        self.frames.set(self.frames.get() + 1);
        context.request_repaint();
        self.closes_in = self.closes_in.map(|left| left - 1);
        if self.closes_in == Some(0) {
            self.closes_in = None;
            match self.asks.get() {
                true => context.windows().raise(),
                false => context.windows().close(),
            }
        }
    }

    fn close_requested(&mut self) -> bool {
        self.closes_in = Some(3);
        false
    }
}

#[test]
fn a_window_with_no_size_has_frames_until_the_program_asked_to_close_does() {
    let _root = crate::reactive::RootScope::new();
    let frames = Rc::new(Cell::new(0));
    let asks = Rc::new(Cell::new(true));
    let program = Saving {
        frames: Rc::clone(&frames),
        asks: Rc::clone(&asks),
        closes_in: None,
    };
    let mut runner = Runner::new(context(), Box::new(program));
    let loaded = Loaded {
        renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
        fonts: None,
    };
    runner
        .start(loaded, Setup::new(Waker::new(|| {})))
        .expect("the renderer loads");
    let frame = |runner: &mut Runner| runner.frame(&mut Nowhere, SafeArea::default());
    frame(&mut runner);
    runner.windows()[0].reports.resized(0, 0);
    frames.set(0);
    assert!(frame(&mut runner).is_none());
    assert_eq!(frames.get(), 0, "a minimised window waits to come back");

    assert!(!runner.os_close());
    for _ in 0..5 {
        frame(&mut runner);
    }
    assert_eq!(frames.get(), 3, "it raised its window to ask, and waits there");

    runner.windows()[0].reports.resized(200, 100);
    asks.set(false);
    assert!(!runner.os_close());
    frame(&mut runner);
    runner.windows()[0].reports.resized(0, 0);
    let wait = frame(&mut runner).and_then(|frame| frame.wait());
    assert!(
        wait.is_some_and(|wait| wait >= Duration::from_millis(100)),
        "what animates there does not run at the display's rate: {wait:?}"
    );
    assert!(frame(&mut runner).is_none());
    assert!(runner.exited(), "it closed without being shown again");
}
