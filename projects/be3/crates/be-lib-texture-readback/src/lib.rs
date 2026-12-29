//! Reads a texture's pixels back from the GPU, for whatever shows or keeps them (a screenshot, a
//! test's picture): beui's renderer, the login session's displays and the Wayland compositor read
//! their textures back with it alike, none of them through another's crate.

use std::sync::mpsc::{Receiver, channel};

/// A texture's pixels, row by row from the top, four bytes a pixel in red, green, blue and alpha
/// order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What a read makes of the texture's alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha {
    /// Every pixel opaque, as a screen shows it whatever its alpha says.
    Opaque,
    /// Each pixel's alpha as the texture holds it.
    Kept,
}

/// The pixels of `texture`, an RGBA or BGRA texture of 8 bits a channel, waiting for the GPU to
/// copy them: none for another format, or if the copy fails.
pub fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    alpha: Alpha,
) -> Option<Pixels> {
    let size = (texture.width(), texture.height());
    copy(device, queue, texture, size, alpha)?.read()
}

/// Pixels on their way from the GPU, which holds them as they were when it was asked to `copy` them.
pub struct Copying {
    device: wgpu::Device,
    submission: wgpu::SubmissionIndex,
    buffer: wgpu::Buffer,
    mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
    width: u32,
    height: u32,
    /// The bytes of a row of `buffer`.
    padded: u32,
    swap: bool,
    alpha: Alpha,
}

/// Has the GPU copy the `(width, height)` pixels at `texture`'s top left, or as many as it has, and
/// does not wait: none for a format `read` reads none of, or for no pixels.
pub fn copy(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
    alpha: Alpha,
) -> Option<Copying> {
    let swap = match texture.format() {
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        _ => return None,
    };
    let (width, height) = (width.min(texture.width()), height.min(texture.height()));
    if width == 0 || height == 0 {
        return None;
    }
    let padded = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("texture readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("texture readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let submission = queue.submit(Some(encoder.finish()));
    let (sender, mapped) = channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    Some(Copying {
        device: device.clone(),
        submission,
        buffer,
        mapped,
        width,
        height,
        padded,
        swap,
        alpha,
    })
}

impl Copying {
    /// The pixels, waiting for the copy, though for nothing the GPU was given after it, as whoever
    /// presents waits while a device is waited for: none if it fails.
    pub fn read(self) -> Option<Pixels> {
        let copied = wgpu::PollType::Wait {
            submission_index: Some(self.submission),
            timeout: None,
        };
        self.device.poll(copied).ok()?;
        // The map is done, but another thread using the device may have taken its answer, and still
        // be about to give it.
        self.mapped.recv().ok()?.ok()?;
        let mapped = self.buffer.slice(..).get_mapped_range().ok()?;
        let row = (self.width * 4) as usize;
        let mut rgba = Vec::with_capacity(row * self.height as usize);
        for line in mapped.chunks(self.padded as usize) {
            rgba.extend_from_slice(&line[..row]);
        }
        drop(mapped);
        if self.swap {
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        if self.alpha == Alpha::Opaque {
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
        }
        Some(Pixels {
            width: self.width,
            height: self.height,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests;
