use super::*;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::Setup;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::renderer::Loaded;
use be_lib_window_system::app::MainWindow;
use beui_runner::{Launch, Runner};

type Log = Signal<Vec<&'static str>>;

struct Nowhere;

impl PlatformHandle for Nowhere {}

struct Failing {
    log: Log,
    frames: u32,
}

impl Program for Failing {
    fn update(&mut self, _context: &Context, _rect: Rect) {
        self.frames += 1;
        self.log.update(|log| log.push("updated"));
        if self.frames == 2 {
            panic!("the second frame went wrong");
        }
    }

    fn exiting(&mut self) {
        self.log.update(|log| log.push("exiting"));
    }
}

#[test]
fn a_runner_whose_program_panics_lets_the_program_exit_and_reports_why() {
    let _root = crate::reactive::RootScope::new();
    let log = create_signal(Vec::new());
    let mut runner = Runner::new(Launch {
        main_window: MainWindow::default(),
        context: context(),
        program: Box::new(Failing { log, frames: 0 }),
        layers: Vec::new(),
    });
    let loaded = Loaded {
        renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
        fonts: None,
    };
    runner
        .start(loaded, Setup::new(Waker::new(|| {})))
        .expect("the renderer loads");
    assert!(runner.frame(&mut Nowhere, SafeArea::default()).is_some());
    assert!(runner.failure().is_none());

    assert!(
        runner.frame(&mut Nowhere, SafeArea::default()).is_none(),
        "a frame whose program panicked draws nothing"
    );
    assert!(
        runner.exited(),
        "the runner stops once its program panicked"
    );
    assert_eq!(runner.failure(), Some("the second frame went wrong"));
    assert_eq!(
        log.update(std::mem::take),
        ["updated", "updated", "exiting"]
    );

    let finished = runner.finish().expect_err("the run ends in an error");
    assert!(
        finished.to_string().contains("the second frame went wrong"),
        "{finished}"
    );
    assert!(
        log.update(std::mem::take).is_empty(),
        "the program hears that it exits once"
    );
}
