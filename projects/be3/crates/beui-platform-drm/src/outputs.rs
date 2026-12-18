use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use be_lib_window_system::app::Setup;
use beui::native::{RendererInfo, WindowOutput};
use be_lib_window_system::window::CursorPixels;
use beui::{Color32, CursorIcon, Pos2, Rect, Vec2, WindowId};
use beui_host::native::GpuSetup;
use beui_runner::renderer::Renderer;

use crate::cursors::{Cursors, Handed, Shape};
use crate::flips::Flips;
use crate::gpu::{Gpu, SoftwareCursor};
use crate::output::Output;
use crate::pointing;
use crate::rotation::Rotation;
use crate::screen::{FORMAT, Frame, Pointer};
use crate::screenshot::{self, Shown};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Hidden,
    /// The image the program handed over, known by its pixels and scale.
    Handed {
        pixels: usize,
        scale: u32,
    },
    Client {
        revision: u64,
        size: Vec2,
        hotspot: Vec2,
    },
}

pub struct Outputs {
    pub outputs: Vec<Output>,
    pub pointer: Pos2,
    /// The cursor image of the window the pointer is over, as the program handed it over.
    pub image: Option<Handed>,
    pub gpu: Rc<Gpu>,
    pub flips: Flips,
    pub hosted: bool,
    cursor: SoftwareCursor,
    cursors: Cursors,
    look: Look,
    placed: Option<Rect>,
    shown: HashMap<String, Option<WindowId>>,
}

impl Outputs {
    pub fn new(gpu: Rc<Gpu>, cursor: SoftwareCursor) -> Self {
        Self {
            outputs: Vec::new(),
            flips: Flips::default(),
            hosted: false,
            pointer: Pos2::ZERO,
            image: None,
            gpu,
            cursor,
            cursors: Cursors::default(),
            look: Look::Hidden,
            placed: None,
            shown: HashMap::default(),
        }
    }

    pub fn under(&self, position: Pos2) -> Option<&Output> {
        self.desktops()
            .find(|output| output.screen.rect.contains(position))
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.desktops().map(|output| output.screen.rect).collect()
    }

    /// The desktop as one picture, as its displays last drew it.
    pub fn screenshot(&self) -> Option<beui_types::Image> {
        let shown: Vec<Shown> = self
            .desktops()
            .filter_map(|output| {
                Some(Shown {
                    rect: output.screen.rect,
                    scale: output.screen.scale,
                    picture: output.screen.capture(&self.gpu)?,
                })
            })
            .collect();
        screenshot::compose(&shown)
    }

    pub fn desktops(&self) -> impl Iterator<Item = &Output> {
        self.outputs.iter().filter(|output| output.on_desktop())
    }

    pub fn pointed(&self) -> Vec<pointing::Screen> {
        self.lit().map(Output::pointed).collect()
    }

    pub fn areas(&self) -> Vec<(Rect, Rotation)> {
        self.lit()
            .map(|output| (output.screen.rect, output.screen.rotation()))
            .collect()
    }

    fn lit(&self) -> impl Iterator<Item = &Output> {
        self.outputs
            .iter()
            .filter(|output| output.shows().is_some())
    }

    pub fn moved_pointer(&mut self) {
        self.replace_pointer();
    }

    fn look(&self) -> Look {
        self.cursor
            .with(|image| {
                image.map(|image| Look::Client {
                    revision: image.revision,
                    size: image.size,
                    hotspot: image.hotspot,
                })
            })
            .unwrap_or_else(|| match &self.image {
                Some(handed) => Look::Handed {
                    pixels: Arc::as_ptr(&handed.pixels.rgba).cast::<u8>() as usize,
                    scale: handed.scale.to_bits(),
                },
                None => Look::Hidden,
            })
    }

    fn shape(&mut self) -> Option<Rc<Shape>> {
        let handed = self.image.as_ref()?;
        Some(self.cursors.get(&self.gpu, handed))
    }

    fn extent(&mut self, look: Look) -> Option<(Vec2, Vec2)> {
        match look {
            Look::Client { size, hotspot, .. } => Some((size, hotspot)),
            Look::Handed { .. } => self.shape().map(|shape| (shape.size, shape.hotspot)),
            Look::Hidden => None,
        }
    }

    fn replace_pointer(&mut self) {
        self.look = self.look();
        let placed = self
            .extent(self.look)
            .map(|(size, hotspot)| Rect::from_min_size(self.pointer - hotspot, size).expand(1.0));
        for output in &mut self.outputs {
            let rect = output.screen.rect;
            if [self.placed, placed]
                .into_iter()
                .flatten()
                .any(|cursor| cursor.intersects(rect))
            {
                output.screen.cursor = true;
            }
        }
        self.placed = placed;
    }

    pub fn prepare<'a>(&mut self, window_of: impl Fn(&str) -> Option<&'a WindowOutput>) -> bool {
        if self.look() != self.look {
            self.replace_pointer();
        }
        for output in &mut self.outputs {
            let window = output.shows().and_then(&window_of);
            let shown = window.map(|window| window.id);
            let empty;
            let window = match window {
                Some(window) => window,
                None => {
                    empty = blank(output.screen.size());
                    &empty
                }
            };
            let background = window.window.appearance.clear_color.into();
            output.clear = background;
            if self.shown.insert(output.id().to_owned(), shown) != Some(shown) {
                output.screen.invalidate();
            } else if window.changed {
                output.screen.change(window, background);
            }
            output.screen.prepare(&self.gpu, window);
        }
        let connected: Vec<String> = self
            .outputs
            .iter()
            .map(|output| output.id().to_owned())
            .collect();
        self.shown.retain(|id, _| connected.contains(id));
        self.outputs.iter().any(Output::wants_frame)
    }

    fn present(&mut self) {
        let gpu = Rc::clone(&self.gpu);
        let client = self.cursor.with(|image| {
            image.map(|image| {
                (
                    gpu.sprite(&image.texture, image.opaque),
                    image.size,
                    image.hotspot,
                )
            })
        });
        let themed = match client {
            Some(_) => None,
            None => self.shape(),
        };
        for output in &mut self.outputs {
            if !output.wants_frame() {
                continue;
            }
            let sprite = match (&client, &themed) {
                (Some((sprite, size, hotspot)), _) => Pointer::Sprite {
                    sprite,
                    size: *size,
                    hotspot: *hotspot,
                },
                (None, Some(shape)) => Pointer::Sprite {
                    sprite: &shape.sprite,
                    size: shape.size,
                    hotspot: shape.hotspot,
                },
                (None, None) => Pointer::Hidden,
            };
            self.flips.drawn(output.id());
            let clear = output.clear;
            let drawn = output.render(
                &gpu,
                Frame {
                    clear,
                    pointer: self.pointer,
                    sprite,
                },
            );
            if let Err(error) = drawn {
                output.fail(error);
            }
        }
    }
}

fn blank(size: Vec2) -> WindowOutput {
    WindowOutput {
        id: WindowId::MAIN,
        size,
        layers: Rc::new(Vec::new()),
        window: be_lib_window_system::window::WindowState::default(),
        changed: true,
        damage: beui::native::Region::NOTHING,
        moved: None,
        pixels_per_point: 1.0,
    }
}

pub struct DisplayRenderer(pub Rc<RefCell<Outputs>>);

impl Renderer for DisplayRenderer {
    fn info(&self) -> RendererInfo {
        RendererInfo {
            rows: vec![("Surface format", format!("{FORMAT:?}"))],
        }
    }

    fn provide(&self, setup: &mut Setup) {
        let outputs = self.0.borrow();
        setup.provide(GpuSetup {
            device: outputs.gpu.device().clone(),
            queue: outputs.gpu.queue().clone(),
            format: FORMAT,
            lost: outputs.gpu.lost().clone(),
        });
        if !outputs.hosted {
            setup.provide(outputs.cursor.clone());
        }
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        let outputs = self.0.borrow();
        let first = outputs.outputs.first()?;
        let (width, height) = first.screen.picture();
        Some(Vec2::new(width as f32, height as f32))
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        false
    }

    fn note(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) {}

    fn present(&mut self, _background: Color32) -> bool {
        self.0.borrow_mut().present();
        false
    }

    fn cursor(&mut self, icon: CursorIcon, scale: f32) -> Option<CursorPixels> {
        let outputs = self.0.borrow();
        let gpu = &outputs.gpu;
        beui_host::native::cursor_pixels(gpu.device(), gpu.queue(), gpu.lost(), icon, scale)
    }
}
