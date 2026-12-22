use std::cell::RefCell;
use std::error::Error;
use std::rc::Rc;

use super::*;
use crate::native::testing::Showing;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};
use be_lib_window_dummy::{Simulation, side_by_side};
use be_lib_window_system::app::{App, MainWindow, SafeArea};
use be_lib_window_system::display::Displays;
use be_lib_window_system::platform::Surface;
use be_lib_window_system::window::WindowSize;
use beui_core::context::RendererInfo;
use beui_core::frame_output::WindowOutput;
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_runner::Launch;
use beui_runner::renderer::{Loaded, Renderer};

/// What a window's surface was drawn: whether each frame changed it, and its pixels.
#[derive(Default)]
struct Drawn {
    changed: Vec<bool>,
    size: (u32, u32),
    middle: [u8; 3],
}

type Surfaces = Rc<RefCell<Vec<Rc<RefCell<Drawn>>>>>;

/// An offscreen surface that says what it was drawn, and what each beside it was.
struct Recorded {
    inner: Box<dyn Renderer>,
    drawn: Rc<RefCell<Drawn>>,
    surfaces: Surfaces,
}

impl Recorded {
    fn new(inner: Box<dyn Renderer>, surfaces: &Surfaces) -> Self {
        let drawn = Rc::<RefCell<Drawn>>::default();
        surfaces.borrow_mut().push(Rc::clone(&drawn));
        Self {
            inner,
            drawn,
            surfaces: Rc::clone(surfaces),
        }
    }
}

impl Renderer for Recorded {
    fn info(&self) -> RendererInfo {
        self.inner.info()
    }

    fn beside(
        &self,
        surface: Surface,
        width: u32,
        height: u32,
    ) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
        let inner = self.inner.beside(surface, width, height)?;
        Ok(Box::new(Self::new(inner, &self.surfaces)))
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.inner.resize(width, height);
    }

    fn physical(&self) -> Option<Vec2> {
        self.inner.physical()
    }

    fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        let changed = self.inner.prepare(output, scale, background);
        self.inner.present(background);
        let mut drawn = self.drawn.borrow_mut();
        drawn.changed.push(changed);
        if let Some(capture) = self.inner.capture() {
            let middle = (capture.height / 2 * capture.width + capture.width / 2) as usize * 4;
            drawn.size = (capture.width, capture.height);
            drawn
                .middle
                .copy_from_slice(&capture.rgba[middle..middle + 3]);
        }
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        panic!("no one sees an offscreen window")
    }

    fn present(&mut self, _background: Color32) -> bool {
        false
    }
}

/// On a platform with two displays, each window draws to a surface of its own at its display's
/// pixels, and a change in one redraws only that one.
#[test]
fn a_window_placed_on_a_second_display_is_drawn_to_its_own_surface() {
    let _root = crate::reactive::RootScope::new();
    let first = WindowSize {
        size: vec2(40.0, 30.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: vec2(32.0, 20.0),
        scale: 2.0,
    };
    let displays = Displays::new(side_by_side(&[first, second]));
    let placement = displays.placement("headless-1");
    let color = create_signal(Color32::from_rgb(255, 0, 0));
    let document = build_node(move || {
        view! {
            <Frame fill={Color32::from_rgb(0, 0, 255)} width={40.0} height={30.0}>
                <Window
                    id={WindowId::next()}
                    size={vec2(32.0, 20.0)}
                    placement={placement.clone()}
                >|_: WindowHandle|
                    <Frame fill={color} width={32.0} height={20.0} />
                </Window>
            </Frame>
        }
    });
    let surfaces = Surfaces::default();
    let loaded = Rc::clone(&surfaces);
    let mut app: Box<dyn App> = Box::new(
        Launch {
            main_window: MainWindow::default(),
            context: context(),
            program: Box::new(Showing(document)),
            layers: Vec::new(),
        }
        .app(Box::new(move |surface| {
            let Surface::Offscreen { width, height } = surface else {
                panic!("the dummy platform draws offscreen");
            };
            Box::pin(async move {
                let surface = OffscreenSurface::new(width, height, Default::default()).await?;
                Ok(Loaded {
                    renderer: Box::new(Recorded::new(Box::new(surface), &loaded)),
                    fonts: None,
                })
            })
        })),
    );
    let mut platform = Simulation::new(first, None, app.windows()[0].reports.clone());
    platform.show_displays(displays);
    platform.wake_with(Waker::new(|| {}));
    app.resumed(&mut platform).expect("the renderer loads");

    let mut frame = || {
        app.frame(&mut platform, SafeArea::default());
        platform.place(app.windows());
        app.present();
    };
    frame();
    assert_eq!(surfaces.borrow().len(), 1, "the second window is not open");
    frame();
    frame();
    let (main, other) = {
        let surfaces = surfaces.borrow();
        assert_eq!(surfaces.len(), 2, "each window has one surface");
        (Rc::clone(&surfaces[0]), Rc::clone(&surfaces[1]))
    };
    assert_eq!(
        (main.borrow().size, main.borrow().middle),
        ((40, 30), [0, 0, 255])
    );
    assert_eq!(
        (other.borrow().size, other.borrow().middle),
        ((64, 40), [255, 0, 0]),
        "the second window is drawn at its display's pixels"
    );

    color.set(Color32::from_rgb(0, 255, 0));
    frame();
    assert_eq!(other.borrow().middle, [0, 255, 0]);
    assert_eq!(
        (
            main.borrow().changed.last().copied(),
            other.borrow().changed.last().copied()
        ),
        (Some(false), Some(true)),
        "only the window that changed is redrawn"
    );
}
