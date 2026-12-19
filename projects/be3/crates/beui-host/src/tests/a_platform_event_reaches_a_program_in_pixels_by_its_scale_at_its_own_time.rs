use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::*;
use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::{App, SafeArea, Setup, Waker};
use be_lib_window_system::event::Event;
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::renderer::Loaded;
use beui_runner::{Launch, Runner};

struct Window;

impl PlatformHandle for Window {}

/// Keeps what the platform's input reached the program as, with when it happened.
#[derive(Default)]
struct Heard(Rc<RefCell<Vec<(Input, f32, Option<Instant>)>>>);

impl Program for Heard {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn input(
        &mut self,
        _window: WindowId,
        input: &Input,
        scale: f32,
        time: Option<Instant>,
    ) -> bool {
        self.0.borrow_mut().push((input.clone(), scale, time));
        false
    }
}

/// A platform hands its input in physical pixels at the scale the window was at, with the time
/// it happened: the runner reads it in points by that scale, and a program taking input hears it
/// as the window's pixels with the scale that makes them those points, at that time.
#[test]
fn a_platform_event_reaches_a_program_in_pixels_by_its_scale_at_its_own_time() {
    let program = Heard::default();
    let heard = Rc::clone(&program.0);
    let mut runner = Runner::new(Launch {
        main_window: MainWindow::default(),
        context: context(),
        program: Box::new(program),
        layers: Vec::new(),
    });
    runner
        .start(
            Loaded {
                renderer: Box::new(crate::native::testing::Screen(vec2(400.0, 200.0))),
                fonts: None,
            },
            Setup::new(Waker::new(|| {})),
        )
        .expect("the renderer loads");
    let happened = Instant::now() - Duration::from_millis(30);
    App::event(
        &mut runner,
        Event::Input {
            window: WindowId::MAIN,
            input: Input::PointerMoved(pos2(200.0, 100.0)),
            at: happened,
            scale: 2.0,
        },
    );
    runner.frame(&mut Window, SafeArea::default());
    let heard: Vec<_> = heard
        .borrow()
        .iter()
        .map(|(input, scale, time)| (input.clone().scaled(1.0 / scale), *time))
        .collect();
    assert_eq!(
        heard,
        [(Input::PointerMoved(pos2(100.0, 50.0)), Some(happened))],
        "the move is in points by the scale it came at, at the time it happened"
    );
}
