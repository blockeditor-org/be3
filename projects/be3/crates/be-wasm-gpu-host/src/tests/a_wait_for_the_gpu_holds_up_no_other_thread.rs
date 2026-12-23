use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// The apps' threads share the host's device, and one that waits for the GPU leaves the others to
/// make and let go of what they draw with meanwhile (the overlay of wgpu-core in
/// third-party/rust/fixups.bzl).
#[test]
fn a_wait_for_the_gpu_holds_up_no_other_thread() {
    let gpu = looking::drawing();
    let (device, queue) = (gpu.device(), gpu.queue());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(
            "@group(0) @binding(0) var<storage, read_write> sums: array<u32>;
            @compute @workgroup_size(1)
            fn main(@builtin(global_invocation_id) id: vec3<u32>) {
                var sum = id.x;
                for (var i = 0u; i < 400000u; i++) { sum = sum * 1664525u + (i ^ (sum >> 3u)); }
                sums[id.x] = sum;
            }"
            .into(),
        ),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    });
    let sums = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 4 * 1024,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: sums.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(1024, 1, 1);
    }
    queue.submit([encoder.finish()]);
    let (waits, done) = (AtomicBool::new(false), AtomicBool::new(false));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            waits.store(true, Ordering::SeqCst);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            done.store(true, Ordering::SeqCst);
        });
        while !waits.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        for _ in 0..100 {
            device
                .create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 4,
                    usage: wgpu::BufferUsages::VERTEX,
                    mapped_at_creation: false,
                })
                .destroy();
        }
        assert!(
            !done.load(Ordering::SeqCst),
            "another thread's buffers waited for the GPU"
        );
    });
}
