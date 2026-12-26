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

/// The texture's pixels as they are read back, in rows of RGBA whatever its format.
fn read(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let (sender, receiver) = std::sync::mpsc::channel();
    read_picture(&gpu.device, &gpu.queue, texture, (4, 4), move |read| {
        sender.send(read).expect("the test waits for it");
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy finishes");
    let (rgba, ..) = receiver
        .recv()
        .expect("it is read")
        .expect("it is a picture");
    rgba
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
        std::iter::repeat_n([30, 20, 10, 255], 16)
            .flatten()
            .collect::<Vec<u8>>(),
        "the picture keeps what the surface showed when copied, read as RGBA"
    );

    let kept: Vec<u8> = (0..64).collect();
    let made = picture_of(&gpu.device, &gpu.queue, &kept, (4, 4));
    assert_eq!(
        read(&gpu, &made),
        kept,
        "a picture kept comes back as it was"
    );

    gpu.imports().lock().unwrap().insert(7, picture);
    let imported =
        crate::canonical::host::Host::import_texture(&mut gpu, 7).expect("the picture is offered");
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
