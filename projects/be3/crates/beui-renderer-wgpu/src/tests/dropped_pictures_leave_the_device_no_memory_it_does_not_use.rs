use crate::present::create_offscreen;

/// The pictures an app that closed leaves: their memory goes back, though smaller textures made
/// between them stay.
#[test]
fn dropped_pictures_leave_the_device_no_memory_it_does_not_use() {
    let gpu = pollster::block_on(create_offscreen(super::FORMAT, Default::default()))
        .expect("a device opens");
    let picture = |height| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 1024,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    };
    // Pictures of 10 MB, each with one of a megabyte.
    let (pictures, kept): (Vec<_>, Vec<_>) =
        (0..12).map(|_| (picture(2560), picture(256))).unzip();
    drop(pictures);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the device is there");

    let report = gpu
        .device
        .generate_allocator_report()
        .expect("the device says what it holds");
    let spare = report.total_reserved_bytes - report.total_allocated_bytes;
    assert!(
        spare <= 16 << 20,
        "{spare} bytes are held for nothing beside {} textures",
        kept.len()
    );
}
