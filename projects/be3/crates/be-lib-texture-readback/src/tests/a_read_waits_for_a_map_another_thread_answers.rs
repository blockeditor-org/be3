use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

/// Whichever thread uses the device next answers a map that is done, so with another at work, as
/// Space's is beside be-host's, that one may still be about to as the read's own wait returns.
#[test]
fn a_read_waits_for_a_map_another_thread_answers() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("the test has lavapipe");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("lavapipe gives a device");
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let done = AtomicBool::new(false);
    let missed = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                let _ = device.poll(wgpu::PollType::Poll);
            }
        });
        let missed = (0..3000)
            .filter(|_| read(&device, &queue, &texture, Alpha::Kept).is_none())
            .count();
        done.store(true, Ordering::Relaxed);
        missed
    });
    assert_eq!(missed, 0, "every read has the texture's pixels");
}
