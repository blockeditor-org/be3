use super::web::*;
use super::*;

/// A map that fails, here one for reading of a buffer made for writing, leaves the buffer
/// unmapped as WebGPU has it, so the next map of it maps: wgpu keeps the failed map's range as
/// though mapped until the buffer is unmapped.
#[test]
fn a_failed_map_leaves_its_buffer_mappable_again() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let buffer = gpu.gpu_device_create_buffer(
        device,
        GpuBufferDescriptor {
            size: 8,
            usage: GpuBufferUsage::MAP_WRITE | GpuBufferUsage::COPY_SRC,
            mapped_at_creation: None,
            label: None,
        },
    );
    let map = |gpu: &mut Gpu, mode, ticket| {
        gpu.gpu_buffer_map_async(
            GpuBuffer(buffer.0),
            mode,
            None,
            None,
            be_wasm_ops::local::Promise::new(ticket),
        )
    };
    map(&mut gpu, GpuMapMode::READ, 1);
    let read: Result<(), MapAsyncError> = settled(&mut gpu, 1);
    assert!(
        read.is_err(),
        "a buffer made for writing does not map for reading"
    );
    assert_eq!(
        gpu.gpu_buffer_map_state(GpuBuffer(buffer.0)),
        GpuBufferMapState::Unmapped
    );
    map(&mut gpu, GpuMapMode::WRITE, 2);
    let write: Result<(), MapAsyncError> = settled(&mut gpu, 2);
    assert!(write.is_ok(), "the buffer maps again after a failed map");
    assert_eq!(
        gpu.gpu_buffer_map_state(GpuBuffer(buffer.0)),
        GpuBufferMapState::Mapped
    );
}
