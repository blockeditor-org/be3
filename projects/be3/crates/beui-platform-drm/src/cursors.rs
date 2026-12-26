//! The pointer's picture: the image the program hands over for its cursor
//! (`WindowState::cursor_image`). A login session has no system cursors
//! (`PlatformHandle::has_system_cursors`), so beui's runner hands over its own icons drawn at the
//! window's scale (projects/be3/decisions/our_own_cursors_where_we_draw_them.md), and the platform
//! only shows images: each uploaded once, and drawn as a sprite.

use std::rc::Rc;
use std::sync::Arc;

use be_lib_geometry::Vec2;
use be_lib_window_system::window::CursorPixels;

use crate::gpu::{Gpu, Sprite};

pub struct Shape {
    pub sprite: Sprite,
    pub size: Vec2,
    pub hotspot: Vec2,
}

/// A cursor image as handed over, with the pixels per point of the window it was drawn for.
#[derive(Clone, Debug)]
pub struct Handed {
    pub pixels: CursorPixels,
    pub scale: f32,
}

impl Handed {
    /// Whether `other` is this image as handed again: the runner hands the same pixels over each
    /// frame, so they are matched by identity, not compared.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.pixels.rgba, &other.pixels.rgba)
            && self.pixels.hotspot == other.pixels.hotspot
            && self.scale == other.scale
    }
}

/// The image last handed over, uploaded.
#[derive(Default)]
pub struct Cursors {
    held: Option<(Handed, Rc<Shape>)>,
}

impl Cursors {
    pub fn get(&mut self, gpu: &Gpu, handed: &Handed) -> Rc<Shape> {
        if let Some((held, shape)) = &self.held
            && held.same(handed)
        {
            return Rc::clone(shape);
        }
        let shape = Rc::new(upload(gpu, handed));
        self.held = Some((handed.clone(), Rc::clone(&shape)));
        shape
    }
}

/// `handed` as a sprite: premultiplied, as sprites are blended, and sized in points.
fn upload(gpu: &Gpu, handed: &Handed) -> Shape {
    let CursorPixels {
        width,
        height,
        hotspot,
        rgba,
    } = &handed.pixels;
    let (width, height) = ((*width).max(1), (*height).max(1));
    let mut premultiplied = vec![0; (width * height * 4) as usize];
    for (to, from) in premultiplied
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(rgba.as_chunks::<4>().0)
    {
        let alpha = u32::from(from[3]);
        for channel in 0..3 {
            to[channel] = ((u32::from(from[channel]) * alpha + 127) / 255) as u8;
        }
        to[3] = from[3];
    }
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("cursor"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue().write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &premultiplied,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    let scale = handed.scale.max(f32::EPSILON);
    Shape {
        sprite: gpu.sprite(&texture, false),
        size: Vec2::new(width as f32, height as f32) / scale,
        hotspot: Vec2::new(hotspot.0 as f32, hotspot.1 as f32) / scale,
    }
}

#[cfg(test)]
mod tests;
