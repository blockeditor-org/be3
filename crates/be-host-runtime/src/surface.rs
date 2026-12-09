use std::cell::RefCell;

use be_sdk_api::ScreenDamage;

use crate::backend::ShownFrame;
use crate::presenter::SurfacePresenter;

thread_local! {
    static GPU: RefCell<Option<(wgpu::Device, wgpu::Queue)>> = const { RefCell::new(None) };
}

pub(super) fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    GPU.with(|gpu| gpu.borrow().clone())
}

/// A copy of what `texture` holds of a painting `(width, height)` pixels at its top left.
pub(super) fn copied(
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
) -> Option<wgpu::Texture> {
    let (device, queue) = gpu()?;
    let size = wgpu::Extent3d {
        width: width.min(texture.width()),
        height: height.min(texture.height()),
        depth_or_array_layers: 1,
    };
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let copy = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("app preview"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: texture.format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("app preview"),
    });
    encoder.copy_texture_to_texture(texture.as_image_copy(), copy.as_image_copy(), size);
    queue.submit([encoder.finish()]);
    Some(copy)
}

pub(super) fn stop() {
    let gpu = GPU.with(|gpu| gpu.borrow_mut().take());
    drop(gpu);
}

pub struct SurfaceFrame {
    pub textures: Vec<PresentedTexture>,
    pub presents: u64,
    pub damage: Option<Vec<ScreenDamage>>,
}

pub use be_wasm_host::PresentedTexture;

impl ShownFrame for SurfaceFrame {
    fn presents(&self) -> u64 {
        self.presents
    }

    fn set_damage(&mut self, damage: Option<Vec<ScreenDamage>>) {
        self.damage = damage;
    }
}

pub struct Presenter;

pub fn presenter(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Presenter, String> {
    GPU.with(|gpu| {
        *gpu.borrow_mut() = Some((device.clone(), queue.clone()));
    });
    Ok(Presenter)
}

impl SurfacePresenter for Presenter {
    type Frame = SurfaceFrame;

    fn retain(&mut self, _: u32, _: &[u32]) {}

    fn release(&mut self, _: u32) {}
}
