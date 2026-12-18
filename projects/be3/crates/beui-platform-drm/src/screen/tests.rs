use super::*;

mod a_scroll_by_part_of_a_pixel_at_the_screens_scale_is_painted_again_not_copied;
mod a_scrolled_window_is_copied_on_the_screen_and_shows_what_a_full_repaint_would;
mod a_turned_screen_captures_its_picture_upright_without_the_pointer;
mod a_turned_screen_draws_its_picture_turned_onto_the_panel;
mod each_screen_shows_its_own_window_at_its_own_scale;
mod settling_tells_the_display_everything_drawn_while_hurried;
mod the_display_is_told_only_what_changed;
mod the_display_is_told_where_the_windows_layers_changed;

use beui::{Color32, pos2};

use be_lib_dmabuf::testing::read;

fn vulkan_device() -> (wgpu::Device, wgpu::Queue) {
    be_lib_dmabuf::testing::vulkan_device(beui_host::native::open_vulkan_device)
}

const WIDTH: u32 = 32;
const HEIGHT: u32 = 24;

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
