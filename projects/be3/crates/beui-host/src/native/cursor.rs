//! beui's cursors as a platform without system cursors shows them (`Renderer::cursor`):
//! `drawn_cursor`'s icons drawn with beui's renderer and read back as the image the platform
//! takes, so it needs neither fonts nor a renderer of its own
//! (projects/be3/decisions/our_own_cursors_where_we_draw_them.md).

use be_lib_texture_readback::Alpha;
use be_lib_window_system::platform::Lost;
use be_lib_window_system::window::{CursorPixels, Rgba};
use beui::native::WindowOutput;
use beui::{Color32, CursorIcon, Pos2, Vec2};
use beui_core::context::Context;
use beui_core::drawn_cursor;

use super::{Renderer, Repaint, Resources};

/// The colour every icon is drawn in, over its own outline and shadow.
pub const COLOR: Color32 = Color32::WHITE;

/// Drawn into, then read back.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The hotspot, in the middle of the picture.
fn hotspot() -> Pos2 {
    Pos2::new(drawn_cursor::EXTENT / 2.0, drawn_cursor::EXTENT / 2.0)
}

/// `icon` as `drawn_cursor` paints it, `drawn_cursor::EXTENT` points square.
fn picture(context: &Context, icon: CursorIcon) -> WindowOutput {
    let mut output = context.run(|context| {
        drawn_cursor::paint(&context.painter(), hotspot(), icon, COLOR);
    });
    let mut window = output.windows.swap_remove(0);
    window.size = Vec2::splat(drawn_cursor::EXTENT);
    window.window.appearance.clear_color = Rgba::TRANSPARENT;
    window
}

/// `icon` drawn at `scale` pixels per point on `device`, as the straight sRGB pixels a platform
/// shows, with its hotspot: none where the GPU cannot hand them back.
pub fn cursor_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lost: &Lost,
    icon: CursorIcon,
    scale: f32,
) -> Option<CursorPixels> {
    let context = super::context();
    context.set_pixels_per_point(scale);
    let output = picture(&context, icon);
    let side = (drawn_cursor::EXTENT * scale).ceil().max(1.0) as u32;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cursor"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let resources = Resources::new(device, FORMAT, lost);
    let mut renderer = Renderer::new(&resources);
    renderer.prepare(
        device,
        queue,
        &output,
        Vec2::splat(side as f32),
        scale,
        Repaint::Everything,
    );
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("cursor"),
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    renderer.render(
        device,
        queue,
        &mut encoder,
        &view,
        (side, side),
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
    );
    queue.submit([encoder.finish()]);
    let mut pixels = be_lib_texture_readback::read(device, queue, &texture, Alpha::Kept)?;
    // The renderer draws premultiplied; the window system takes straight alpha.
    for pixel in pixels.rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let at = hotspot();
    Some(CursorPixels {
        width: pixels.width,
        height: pixels.height,
        hotspot: ((at.x * scale).round() as u32, (at.y * scale).round() as u32),
        rgba: pixels.rgba.into(),
    })
}

#[cfg(test)]
mod tests;
