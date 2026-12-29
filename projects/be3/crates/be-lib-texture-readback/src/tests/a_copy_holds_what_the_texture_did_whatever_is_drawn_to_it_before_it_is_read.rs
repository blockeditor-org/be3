use super::*;

#[test]
fn a_copy_holds_what_the_texture_did_whatever_is_drawn_to_it_before_it_is_read() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("the test has lavapipe");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("lavapipe gives a device");
    let size = wgpu::Extent3d {
        width: 3,
        height: 2,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let draw = |first: u8| {
        let pixels: Vec<u8> = (first..first + 24).collect();
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(12),
            rows_per_image: None,
        };
        queue.write_texture(texture.as_image_copy(), &pixels, layout, size);
        queue.submit([]);
    };
    draw(0);
    let part = copy(&device, &queue, &texture, (2, 9), Alpha::Kept).expect("it is copied");
    let nothing = copy(&device, &queue, &texture, (0, 2), Alpha::Kept);
    assert!(nothing.is_none(), "there are no pixels to copy");
    draw(100);
    let read = part.read().expect("it is read");
    assert_eq!((read.width, read.height), (2, 2), "as many as it has");
    assert_eq!(
        read.rgba,
        [2, 1, 0, 3, 6, 5, 4, 7, 14, 13, 12, 15, 18, 17, 16, 19]
    );
}
