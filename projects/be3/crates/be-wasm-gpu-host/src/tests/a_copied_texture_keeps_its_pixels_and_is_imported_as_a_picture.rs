use super::looking::*;
use super::web::*;
use super::*;

const SIZE: wgpu::Extent3d = wgpu::Extent3d {
    width: 4,
    height: 4,
    depth_or_array_layers: 1,
};

fn filled(gpu: &Gpu, texture: &wgpu::Texture, pixel: [u8; 4]) {
    let rgba: Vec<u8> = std::iter::repeat_n(pixel, 16).flatten().collect();
    gpu.queue.write_texture(
        texture.as_image_copy(),
        &rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(16),
            rows_per_image: Some(4),
        },
        SIZE,
    );
}

fn read(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(4),
            },
        },
        SIZE,
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy finishes");
    let mapped = buffer.slice(..).get_mapped_range().expect("it maps");
    mapped
        .chunks(256)
        .flat_map(|row| row[..16].to_vec())
        .collect()
}

/// A picture of a surface handed to another instance (`copy_texture`, a preview's) keeps what
/// the surface showed when copied, whatever is drawn to it next, in the surface's format, and
/// the instance it is offered to imports it to read.
#[test]
fn a_copied_texture_keeps_its_pixels_and_is_imported_as_a_picture() {
    let mut gpu = drawing();
    let _device = device(&mut gpu, Vec::new()).unwrap();
    let surface = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface"),
        size: SIZE,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: crate::SURFACE_USAGE | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    filled(&gpu, &surface, [10, 20, 30, 255]);
    let picture = copy_texture(&gpu.device, &gpu.queue, &surface, (4, 4));
    let painted = copy_texture(&gpu.device, &gpu.queue, &surface, (3, 2));
    assert_eq!(
        (painted.width(), painted.height()),
        (3, 2),
        "a picture holds only what was painted, at the surface's top left"
    );
    filled(&gpu, &surface, [200, 0, 0, 255]);
    assert_eq!(picture.format(), wgpu::TextureFormat::Bgra8Unorm);
    assert_eq!(picture.size(), SIZE);
    assert_eq!(
        read(&gpu, &picture),
        std::iter::repeat_n([10, 20, 30, 255], 16)
            .flatten()
            .collect::<Vec<u8>>(),
        "the picture keeps what the surface showed when copied"
    );

    gpu.imports().lock().unwrap().insert(7, picture);
    let imported = be_wasm_gpu_abi::embed::host::Host::import_texture(&mut gpu, 7)
        .expect("the picture is offered");
    assert_eq!(
        gpu.gpu_texture_format(GpuTexture(imported.0)),
        GpuTextureFormat::Bgra8unorm
    );
    // Only read: sampled, and copied from.
    assert_eq!(
        gpu.gpu_texture_usage(GpuTexture(imported.0)),
        GpuTextureUsage::TEXTURE_BINDING | GpuTextureUsage::COPY_SRC
    );
}
