use be_lib_window_system::platform::Changed;
use beui::{Rect, Vec2, vec2};
use smithay::utils::{Physical, Rectangle};

use crate::gpu::{Gpu, Sprite};
use crate::rotation::{Rotation, Turn};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

pub enum Pointer<'a> {
    Hidden,
    Sprite {
        sprite: &'a Sprite,
        size: Vec2,
        hotspot: Vec2,
    },
}

pub type Damage = Option<Vec<Rectangle<i32, Physical>>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Extent {
    #[default]
    Nothing,
    Area(Rectangle<i32, Physical>),
    Everything,
}

impl Extent {
    fn of(damage: &Damage) -> Self {
        match damage {
            None => Self::Everything,
            Some(rects) => rects
                .iter()
                .fold(Self::Nothing, |drawn, rect| drawn.union(Self::Area(*rect))),
        }
    }

    fn union(self, other: Self) -> Self {
        match (self, other) {
            (Self::Nothing, drawn) | (drawn, Self::Nothing) => drawn,
            (Self::Area(area), Self::Area(other)) => Self::Area(area.merge(other)),
            _ => Self::Everything,
        }
    }

    fn add_to(self, damage: Damage) -> Damage {
        match self {
            Self::Nothing => damage,
            Self::Everything => None,
            Self::Area(area) => damage.map(|mut rects| {
                rects.push(area);
                rects
            }),
        }
    }
}

pub struct Frame<'a> {
    pub pointer: beui::Pos2,
    pub sprite: Pointer<'a>,
}

/// The picture of the window a screen shows, as the program drew it last.
struct Picture {
    texture: wgpu::Texture,
    sprite: Sprite,
}

pub struct Screen {
    size: (u32, u32),
    rotation: Rotation,
    picture: (u32, u32),
    pub rect: Rect,
    pub scale: f32,
    pub zoom: f32,
    shown: Option<Picture>,
    /// Where the picture changed since it was last drawn on the panel, in the panel's pixels.
    changed: Damage,
    pub cursor: bool,
    drawn_cursor: Option<Rectangle<i32, Physical>>,
    last: Extent,
    hurried: Option<Extent>,
    settling: Extent,
}

impl Screen {
    pub fn new(size: (u32, u32), rotation: Rotation) -> Self {
        let picture = rotation.turned(size);
        Self {
            size,
            rotation,
            picture,
            rect: Rect::ZERO,
            scale: 1.0,
            zoom: 1.0,
            shown: None,
            changed: None,
            cursor: false,
            drawn_cursor: None,
            last: Extent::Nothing,
            hurried: None,
            settling: Extent::Nothing,
        }
    }

    pub fn picture(&self) -> (u32, u32) {
        self.picture
    }

    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    /// Reads back the last picture drawn, upright and without the pointer.
    pub fn capture(&self, gpu: &Gpu) -> Option<beui_runner::renderer::Capture> {
        let pixels = be_lib_texture_readback::read(
            gpu.device(),
            gpu.queue(),
            &self.shown.as_ref()?.texture,
            be_lib_texture_readback::Alpha::Opaque,
        )?;
        Some(beui_runner::renderer::Capture {
            width: pixels.width,
            height: pixels.height,
            rgba: pixels.rgba,
        })
    }

    fn picture_size(&self) -> Vec2 {
        vec2(self.picture.0 as f32, self.picture.1 as f32)
    }

    fn on_panel(&self, rect: [f32; 4]) -> [f32; 4] {
        self.rotation.rect_to_panel(self.picture_size(), rect)
    }

    pub fn invalidate(&mut self) {
        self.changed = None;
    }

    /// Shows `texture`, the picture of its window, which `changed` there since it was last handed
    /// over.
    pub fn show(&mut self, gpu: &Gpu, texture: &wgpu::Texture, changed: &Changed) {
        if self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.texture != *texture)
        {
            self.shown = Some(Picture {
                texture: texture.clone(),
                sprite: gpu.sprite(texture, true),
            });
            self.changed = None;
            return;
        }
        let Changed::Parts(parts) = changed else {
            self.changed = None;
            return;
        };
        if let Some(mut changed) = self.changed.take() {
            let covers = self.covers(texture);
            let parts = parts.iter();
            changed.extend(parts.map(|part| self.panel_part(texture, covers, *part)));
            self.changed = Some(changed);
        }
    }

    /// Shows nothing, as where no window is.
    pub fn clear(&mut self) {
        if self.shown.take().is_some() {
            self.changed = None;
        }
    }

    /// How much of the screen's upright picture `texture` covers, from its top left: all of it,
    /// but on a mirror, which shows another display's window at a scale of its own.
    fn covers(&self, texture: &wgpu::Texture) -> Vec2 {
        match (texture.width(), texture.height()) == self.picture {
            true => self.picture_size(),
            false => self.rect.size() * self.scale,
        }
    }

    /// Where `part` of `texture`, which `covers` that much of the picture, is on the panel.
    fn panel_part(
        &self,
        texture: &wgpu::Texture,
        covers: Vec2,
        [x, y, width, height]: [u32; 4],
    ) -> Rectangle<i32, Physical> {
        let size = vec2(texture.width() as f32, texture.height() as f32);
        let mut part = [
            x as f32 / size.x * covers.x,
            y as f32 / size.y * covers.y,
            (x + width) as f32 / size.x * covers.x,
            (y + height) as f32 / size.y * covers.y,
        ];
        if covers != size {
            // Scaled, each pixel is blended with those beside it: the picture's where it is
            // enlarged, which reach a whole one of them further.
            let reach = vec2((covers.x / size.x).max(1.0), (covers.y / size.y).max(1.0));
            part = [
                part[0] - reach.x,
                part[1] - reach.y,
                part[2] + reach.x,
                part[3] + reach.y,
            ];
        }
        self.within_panel(self.on_panel(part))
    }

    /// The panel's whole pixels `rect` touches.
    fn within_panel(&self, [left, top, right, bottom]: [f32; 4]) -> Rectangle<i32, Physical> {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let left = left.floor().clamp(0.0, width) as i32;
        let top = top.floor().clamp(0.0, height) as i32;
        let right = right.ceil().clamp(0.0, width) as i32;
        let bottom = bottom.ceil().clamp(0.0, height) as i32;
        Rectangle::new((left, top).into(), (right - left, bottom - top).into())
    }

    pub fn hurry(&mut self) {
        self.hurried = Some(self.last);
    }

    pub fn settle(&mut self) {
        if let Some(hurried) = self.hurried.take() {
            self.settling = self.settling.union(hurried);
        }
    }

    pub fn dirty(&self) -> bool {
        self.changed
            .as_ref()
            .is_none_or(|changed| !changed.is_empty())
            || self.cursor
            || self.settling != Extent::Nothing
    }

    pub fn draw(
        &mut self,
        gpu: &Gpu,
        frame: &Frame<'_>,
        target: &wgpu::Texture,
    ) -> (wgpu::CommandBuffer, Damage) {
        let mut encoder = gpu
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("output"),
            });
        let mut damage = self.changed.replace(Vec::new());
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        match &self.shown {
            Some(shown)
                if self.rotation == Rotation::Normal
                    && (shown.texture.width(), shown.texture.height()) == self.size =>
            {
                encoder.copy_texture_to_texture(
                    shown.texture.as_image_copy(),
                    target.as_image_copy(),
                    wgpu::Extent3d {
                        width: self.size.0,
                        height: self.size.1,
                        depth_or_array_layers: 1,
                    },
                );
            }
            shown => {
                clear(&mut encoder, &view);
                if let Some(shown) = shown {
                    let covers = self.covers(&shown.texture);
                    gpu.paint_sprite(
                        &mut encoder,
                        &view,
                        self.size,
                        self.on_panel([0.0, 0.0, covers.x, covers.y]),
                        &shown.sprite,
                        self.rotation,
                    );
                }
            }
        }
        let cursor = self.paint_cursor(gpu, &mut encoder, &view, frame);
        if let Some(damage) = &mut damage {
            damage.extend(self.drawn_cursor.into_iter().chain(cursor));
        }
        self.drawn_cursor = cursor;
        self.cursor = false;
        self.last = Extent::of(&damage);
        if let Some(hurried) = &mut self.hurried {
            *hurried = hurried.union(self.last);
        }
        let damage = std::mem::take(&mut self.settling).add_to(damage);
        (encoder.finish(), damage)
    }

    fn paint_cursor(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        frame: &Frame<'_>,
    ) -> Option<Rectangle<i32, Physical>> {
        let (sprite, size, hotspot) = match &frame.sprite {
            Pointer::Hidden => return None,
            Pointer::Sprite {
                sprite,
                size,
                hotspot,
            } => (*sprite, *size, *hotspot),
        };
        let scale = self.scale;
        let left = (frame.pointer.x - hotspot.x - self.rect.min.x) * scale;
        let top = (frame.pointer.y - hotspot.y - self.rect.min.y) * scale;
        let rect = [left, top, left + size.x * scale, top + size.y * scale];
        let picture = self.picture_size();
        if rect[2] <= 0.0 || rect[3] <= 0.0 || rect[0] >= picture.x || rect[1] >= picture.y {
            return None;
        }
        let rect = self.on_panel(rect);
        gpu.paint_sprite(encoder, view, self.size, rect, sprite, self.rotation);
        Some(self.within_panel(rect))
    }
}

/// Clears what the picture does not cover: all of a screen showing none, and what a mirror of
/// another shape leaves.
fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("output clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

#[cfg(test)]
mod tests;
