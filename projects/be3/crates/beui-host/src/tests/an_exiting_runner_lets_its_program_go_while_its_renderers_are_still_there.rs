use super::*;
use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::Setup;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::renderer::{Loaded, Renderer};
use beui_runner::{Launch, Runner};

type Log = Signal<Vec<&'static str>>;

struct Screen(Log);

impl Renderer for Screen {
    fn info(&self) -> RendererInfo {
        RendererInfo::default()
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(200.0, 100.0))
    }

    fn prepare(
        &mut self,
        output: &crate::native::WindowOutput,
        _scale: f32,
        _background: Color32,
    ) -> bool {
        output.changed
    }

    fn present(&mut self, _background: Color32) -> bool {
        self.0.update(|log| log.push("presented"));
        false
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.0.update(|log| log.push("renderer dropped"));
    }
}

struct Nowhere;

impl PlatformHandle for Nowhere {}

struct Holding(Log);

impl Program for Holding {
    fn update(&mut self, _context: &Context, _rect: Rect) {
        self.0.update(|log| log.push("updated"));
    }

    fn exiting(&mut self) {
        self.0.update(|log| log.push("exiting"));
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        self.0.update(|log| log.push("program dropped"));
    }
}

#[test]
fn an_exiting_runner_lets_its_program_go_while_its_renderers_are_still_there() {
    let _root = crate::reactive::RootScope::new();
    let log = create_signal(Vec::new());
    let mut runner = Runner::new(Launch {
        main_window: MainWindow::default(),
        context: context(),
        program: Box::new(Holding(log)),
        layers: Vec::new(),
    });
    let loaded = Loaded {
        renderer: Box::new(Screen(log)),
        fonts: None,
    };
    runner
        .start(loaded, Setup::new(Waker::new(|| {})))
        .expect("the renderer loads");
    runner
        .frame(&mut Nowhere, SafeArea::default())
        .expect("a loaded runner draws");
    runner.present();

    runner.exit();
    assert_eq!(
        log.update(std::mem::take),
        ["updated", "presented", "exiting", "program dropped"]
    );
    runner.present();
    assert!(
        log.update(std::mem::take).is_empty(),
        "an exited runner presents nothing more"
    );
    assert!(
        runner.frame(&mut Nowhere, SafeArea::default()).is_none(),
        "an exited runner draws nothing more"
    );
    runner.exit();
    assert!(
        log.update(std::mem::take).is_empty(),
        "the program hears that it exits once"
    );

    drop(runner);
    assert_eq!(log.update(std::mem::take), ["renderer dropped"]);
}
