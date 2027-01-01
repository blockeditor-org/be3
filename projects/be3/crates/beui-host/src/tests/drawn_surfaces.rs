//! Windows drawn for real to surfaces no one sees, which say what they were drawn.

use std::cell::RefCell;
use std::error::Error;
use std::rc::Rc;

use super::*;
use crate::native::testing::Showing;
use be_lib_window_system::app::App;
use be_lib_window_system::platform::Surface;
use beui_core::context::RendererInfo;
use beui_core::frame_output::WindowOutput;
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_runner::Runner;
use beui_runner::renderer::{Loaded, Renderer};

/// What a window's surface was drawn: whether each frame changed it, and its pixels.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) changed: Vec<bool>,
    pub(super) size: (u32, u32),
    pub(super) middle: [u8; 3],
}

pub(super) type Surfaces = Rc<RefCell<Vec<Rc<RefCell<Drawn>>>>>;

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

/// A program showing `document`, each of whose windows is added to `surfaces` as it gets a surface.
pub(super) fn recorded(document: Document, surfaces: &Surfaces) -> Box<dyn App> {
    let loaded = Rc::clone(surfaces);
    Box::new(
        Runner::new(context(), Box::new(Showing(document))).load(Box::new(move |surface| {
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
    )
}
