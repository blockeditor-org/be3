use super::*;

mod a_mirror_larger_than_its_window_is_told_as_far_as_a_change_blends;
mod a_mirror_shows_the_window_at_its_own_scale_and_black_past_it;
mod a_turned_screen_captures_its_picture_upright_without_the_pointer;
mod a_turned_screen_draws_its_picture_turned_onto_the_panel;
mod each_screen_shows_its_own_window_at_its_own_scale;
mod settling_tells_the_display_everything_drawn_while_hurried;
mod the_display_is_told_only_what_changed;

use be_lib_geometry::pos2;

use be_lib_dmabuf::testing::read;

fn vulkan_device() -> (wgpu::Device, wgpu::Queue) {
    be_lib_dmabuf::testing::vulkan_device(beui_renderer_wgpu::present::open_vulkan_device)
}

const WIDTH: u32 = 32;
const HEIGHT: u32 = 24;

const RED: [u8; 4] = [0, 0, 255, 255];
const BLUE: [u8; 4] = [255, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The picture of a window, `width` by `height` pixels of `color`.
fn picture(gpu: &Gpu, (width, height): (u32, u32), color: [u8; 4]) -> wgpu::Texture {
    let texture = gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("screen test picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    fill(gpu, &texture, [0, 0, width, height], color);
    texture
}

/// Fills `[x, y, width, height]` of `texture` with `color`, as the program draws there.
fn fill(gpu: &Gpu, texture: &wgpu::Texture, [x, y, width, height]: [u32; 4], color: [u8; 4]) {
    gpu.queue().write_texture(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d { x, y, z: 0 },
            ..texture.as_image_copy()
        },
        &color.repeat((width * height) as usize),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// A frame with no pointer in it.
fn unpointed() -> Frame<'static> {
    Frame {
        pointer: pos2(0.0, 0.0),
        sprite: Pointer::Hidden,
    }
}

fn target(gpu: &Gpu) -> wgpu::Texture {
    gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("screen test target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * WIDTH + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}
