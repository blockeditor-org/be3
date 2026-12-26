use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use be_lib_geometry::{Pos2, Rect, Vec2};
use be_lib_ui_types::WindowId;
use be_lib_window_system::app::AppWindow;
use be_lib_window_system::platform::Changed;

use crate::cursors::{Cursors, Handed, Shape};
use crate::flips::Flips;
use crate::gpu::{Gpu, SoftwareCursor};
use crate::output::Output;
use crate::pointing;
use crate::rotation::Rotation;
use crate::screen::{Frame, Pointer};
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
    /// Whether the pointer is drawn: not on e-paper until a mouse moves it, nor once a pen or a
    /// finger presses.
    pointing: bool,
    /// The cursor image of the window the pointer is over, as the program handed it over.
    pub image: Option<Handed>,
    pub gpu: Rc<Gpu>,
    pub flips: Flips,
    cursor: SoftwareCursor,
    cursors: Cursors,
    look: Look,
    placed: Option<Rect>,
    /// The window each display further than the first shows, by the display's id.
    pub windows: HashMap<String, WindowId>,
    pub pictures: Rc<RefCell<Pictures>>,
}

/// The latest picture of each window the program has open, which a display that comes to show it
/// takes at once.
#[derive(Default)]
pub struct Pictures(HashMap<WindowId, Picture>);

struct Picture {
    texture: wgpu::Texture,
    /// Where it changed since the displays last took it.
    changed: Changed,
}

impl Pictures {
    /// Takes `texture`, the picture of `window` as just drawn, which `changed` it there.
    pub fn drew(&mut self, window: WindowId, texture: &wgpu::Texture, changed: Changed) {
        let changed = match self.0.remove(&window) {
            Some(held) if held.texture == *texture => held.changed.and(changed),
            _ => Changed::Everything,
        };
        self.0.insert(
            window,
            Picture {
                texture: texture.clone(),
                changed,
            },
        );
    }

    /// Lets go of the picture of each window that closed, the others being `open`.
    pub fn keep(&mut self, open: &[AppWindow]) {
        self.0
            .retain(|window, _| open.iter().any(|open| open.id == *window));
    }
}

impl Outputs {
    pub fn new(gpu: Rc<Gpu>, cursor: SoftwareCursor, pictures: Rc<RefCell<Pictures>>) -> Self {
        Self {
            outputs: Vec::new(),
            flips: Flips::default(),
            pointer: Pos2::ZERO,
            pointing: true,
            image: None,
            gpu,
            cursor,
            cursors: Cursors::default(),
            look: Look::Hidden,
            placed: None,
            windows: HashMap::default(),
            pictures,
        }
    }

    pub fn under(&self, position: Pos2) -> Option<&Output> {
        self.desktops()
            .find(|output| output.screen.rect.contains(position))
    }

    /// The window the display `id` shows: the main window on the first, and on each other the one
    /// the program opened there.
    pub fn window_on(&self, id: &str) -> Option<WindowId> {
        match self.desktops().next()?.id() == id {
            true => Some(WindowId::MAIN),
            false => self.windows.get(id).copied(),
        }
    }

    /// The display `window` is on.
    pub fn showing(&self, window: WindowId) -> Option<&Output> {
        self.desktops()
            .find(|output| self.window_on(output.id()) == Some(window))
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.desktops().map(|output| output.screen.rect).collect()
    }

    /// The desktop as one picture, as its displays last drew it.
    pub fn screenshot(&self) -> Option<be_lib_texture_readback::Pixels> {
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

    /// Draws the pointer at `pointer`.
    pub fn place_pointer(&mut self, pointer: Pos2) {
        self.pointer = pointer;
        self.pointing = true;
        self.replace_pointer();
    }

    /// Draws no pointer until it is placed again.
    pub fn hide_pointer(&mut self) {
        self.pointing = false;
        self.follow_cursor();
    }

    fn look(&self) -> Look {
        if !self.pointing {
            return Look::Hidden;
        }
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

    /// Follows the cursor image of the window the pointer is over, or the one a program window
    /// under it asked for (`SoftwareCursor`).
    pub fn follow_cursor(&mut self) {
        if self.look() != self.look {
            self.replace_pointer();
        }
    }

    pub fn wants_frame(&self) -> bool {
        self.outputs.iter().any(Output::wants_frame)
    }

    /// Has each display show the picture of its window, or nothing where it has none.
    pub fn show(&mut self) {
        let mut pictures = self.pictures.borrow_mut();
        let windows: Vec<_> = self
            .outputs
            .iter()
            .map(|output| self.window_on(output.shows()?))
            .collect();
        for (output, window) in self.outputs.iter_mut().zip(windows) {
            match window.and_then(|window| pictures.0.get(&window)) {
                Some(picture) => output
                    .screen
                    .show(&self.gpu, &picture.texture, &picture.changed),
                None => output.screen.clear(),
            }
        }
        for picture in pictures.0.values_mut() {
            picture.changed = Changed::NOTHING;
        }
    }

    /// Draws each display that has something new and is free to, its window's picture under the
    /// pointer.
    pub fn present(&mut self) {
        let gpu = Rc::clone(&self.gpu);
        let client = self.cursor.with(|image| {
            image.filter(|_| self.pointing).map(|image| {
                (
                    gpu.sprite(&image.texture, image.opaque),
                    image.size,
                    image.hotspot,
                )
            })
        });
        let themed = match client {
            Some(_) => None,
            None if self.pointing => self.shape(),
            None => None,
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
            let drawn = output.render(
                &gpu,
                Frame {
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
