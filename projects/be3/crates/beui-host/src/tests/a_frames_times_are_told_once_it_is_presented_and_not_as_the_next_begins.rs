use super::*;
use be_lib_window_system::app::{SafeArea, Setup, Waker};
use be_lib_window_system::platform::PlatformHandle;
use beui_core::context::RendererInfo;
use beui_core::frame_output::WindowOutput;
use beui_core::program::FrameTiming;
use beui_runner::Runner;
use beui_runner::renderer::{Loaded, Renderer};

struct Nowhere;

impl PlatformHandle for Nowhere {}

/// A surface with no texture to give the first times it is asked.
struct Busy(u32);

impl Renderer for Busy {
    fn info(&self) -> RendererInfo {
        RendererInfo::default()
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(200.0, 100.0))
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        true
    }

    fn present(&mut self, _background: Color32) -> bool {
        self.0 = self.0.saturating_sub(1);
        self.0 > 0
    }
}

struct Told(Rc<RefCell<Vec<FrameTiming>>>);

impl Program for Told {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn framed(&mut self, frame: &FrameTiming) {
        self.0.borrow_mut().push(*frame);
    }
}

/// What a program does with a frame's times (be-host reports them to Android) is done while the
/// display shows that frame, not at the cost of the next.
#[test]
fn a_frames_times_are_told_once_it_is_presented_and_not_as_the_next_begins() {
    let _root = crate::reactive::RootScope::new();
    let told = Rc::new(RefCell::new(Vec::new()));
    let mut runner = Runner::new(context(), Box::new(Told(told.clone())));
    let loaded = Loaded {
        renderer: Box::new(Busy(2)),
        fonts: None,
    };
    runner
        .start(loaded, Setup::new(Waker::new(|| {})))
        .expect("the renderer loads");
    let frame = |runner: &mut Runner| {
        runner.frame(&mut Nowhere, SafeArea::default());
    };

    frame(&mut runner);
    assert!(runner.present(), "the surface had no texture yet");
    assert_eq!(told.borrow().len(), 0, "it is presented again");
    assert!(!runner.present());
    assert_eq!(told.borrow().len(), 1, "told as it is handed over");
    assert!(
        !told.borrow()[0].presented.is_zero(),
        "with how long that took"
    );

    // One nobody presents is told of as the next begins.
    frame(&mut runner);
    assert_eq!(told.borrow().len(), 1);
    frame(&mut runner);
    assert_eq!(told.borrow().len(), 2);
    assert!(told.borrow()[1].presented.is_zero());
}
