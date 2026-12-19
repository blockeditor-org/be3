use super::*;
use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::Setup;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::window::WindowState;
use beui_runner::renderer::Loaded;
use beui_runner::{Launch, Runner};

struct Window(Vec<Option<Rect>>);

impl PlatformHandle for Window {
    fn show_window(&mut self, window: &WindowState, _shown: &WindowState) {
        self.0
            .push(window.requests.ime.as_ref().map(|area| area.cursor));
    }
}

struct Field;

impl Program for Field {
    fn update(&mut self, context: &Context, _rect: Rect) {
        context.set_ime_area(Some(ImeArea {
            rect: Rect::from_min_max(pos2(10.0, 10.0), pos2(30.0, 20.0)),
            cursor: Rect::from_min_max(pos2(12.0, 10.0), pos2(13.0, 20.0)),
            text: None,
            keyboard: Keyboard::Shown { asks: 0 },
        }));
    }
}

#[test]
fn the_window_is_told_where_the_caret_is_in_its_own_units() {
    let mut runner = Runner::new(Launch {
        main_window: MainWindow::default(),
        context: context(),
        program: Box::new(Field),
        layers: Vec::new(),
    });
    runner
        .start(
            Loaded {
                renderer: Box::new(crate::native::testing::Screen(vec2(300.0, 150.0))),
                fonts: None,
            },
            Setup::new(Waker::new(|| {})),
        )
        .expect("the renderer loads");
    runner.windows()[0].reports.scaled(1.5);
    runner.context().set_zoom_factor(2.0);
    let mut window = Window(Vec::new());

    runner.frame(&mut window, SafeArea::default());
    assert_eq!(runner.context().pixels_per_point(), 3.0);
    assert_eq!(
        std::mem::take(&mut window.0),
        [Some(Rect::from_min_max(pos2(24.0, 20.0), pos2(26.0, 40.0)))],
        "the caret is in the window's units, twice its points at a zoom of 2"
    );

    runner.frame(&mut window, SafeArea::default());
    assert!(
        std::mem::take(&mut window.0).is_empty(),
        "an unchanged window is not told again"
    );

    runner.context().set_zoom_factor(1.0);
    runner.frame(&mut window, SafeArea::default());
    assert_eq!(
        std::mem::take(&mut window.0),
        [Some(Rect::from_min_max(pos2(12.0, 10.0), pos2(13.0, 20.0)))],
        "zooming moves the caret in the window although the program's points stayed put"
    );
}
