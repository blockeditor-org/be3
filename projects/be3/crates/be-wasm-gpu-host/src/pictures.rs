//! The pictures of surfaces a host passes between its instances (a preview's), and the one place
//! they leave the GPU or come from off it: a picture kept (a block's thumbnail).

/// A picture off the GPU: its pixels in rows of RGBA, with its width and height.
pub type Pixels = (Vec<u8>, u32, u32);

/// A copy of the `(width, height)` pixels at `texture`'s top left, made on `queue`, which keeps
/// what they show now whatever is drawn to `texture` next: a picture of a surface handed to
/// another instance (a preview's), which samples it and may copy it again. A surface's texture
/// may be larger than what was painted on it (`Presentation::canvas`), which is all the picture
/// holds.
pub fn copy_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width: width.clamp(1, texture.width()),
        height: height.clamp(1, texture.height()),
        depth_or_array_layers: 1,
    };
    let copy = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture of a surface"),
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
        label: Some("picture of a surface"),
    });
    encoder.copy_texture_to_texture(texture.as_image_copy(), copy.as_image_copy(), size);
    queue.submit([encoder.finish()]);
    copy
}

/// A texture of `width` by `height` pixels, `rgba` in rows of RGBA, sRGB: a picture kept, for an
/// instance to import.
pub fn picture_of(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: &[u8],
    (width, height): (u32, u32),
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("thumbnail"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    texture
}

/// Reads the `(width, height)` pixels at `texture`'s top left back from the GPU, and hands `read`
/// them, as many as the texture has where it is smaller, once the device was polled past the copy: at once None for an empty picture or a
/// format it does not read. Answers the copy, which is all there is to wait for.
pub fn read_picture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
    read: impl FnOnce(Option<Pixels>) + wgpu::WasmNotSend + 'static,
) -> Option<wgpu::SubmissionIndex> {
    let swapped = match texture.format() {
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        _ => {
            read(None);
            return None;
        }
    };
    let (width, height) = (width.min(texture.width()), height.min(texture.height()));
    if width == 0 || height == 0 {
        read(None);
        return None;
    }
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("thumbnail readback"),
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("thumbnail readback"),
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let copy = queue.submit([encoder.finish()]);
    let mapped = buffer.clone();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let bytes = result
                .ok()
                .and_then(|()| mapped.slice(..).get_mapped_range().ok());
            read(bytes.map(|bytes| {
                let mut rgba = Vec::with_capacity((width * height * 4) as usize);
                for line in bytes.chunks(row as usize) {
                    rgba.extend_from_slice(&line[..(width * 4) as usize]);
                }
                if swapped {
                    for pixel in rgba.chunks_exact_mut(4) {
                        pixel.swap(0, 2);
                    }
                }
                (rgba, width, height)
            }));
        });
    Some(copy)
}
