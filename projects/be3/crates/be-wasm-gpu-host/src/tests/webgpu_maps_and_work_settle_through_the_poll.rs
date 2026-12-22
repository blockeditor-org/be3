use super::web::*;
use super::*;

#[test]
fn webgpu_maps_and_work_settle_through_the_poll() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let queue = gpu.gpu_device_queue(device);
    let buffer = gpu.gpu_device_create_buffer(
        device,
        buffer(GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST),
    );
    assert_eq!(
        gpu.gpu_buffer_map_state(buffer),
        GpuBufferMapState::Unmapped
    );
    gpu.gpu_queue_write_buffer_with_copy(queue, buffer, 0, vec![1, 2, 3, 4], None, None)
        .expect("the data covers what was asked");
    let working = gpu.on_submitted_work_done(queue);
    let () = settled(&mut gpu, working);

    let mapping = gpu.map_async(buffer, GpuMapMode::READ, None, Some(4));
    let mapped: Result<(), MapAsyncError> = settled(&mut gpu, mapping);
    assert!(mapped.is_ok());
    assert_eq!(gpu.gpu_buffer_map_state(buffer), GpuBufferMapState::Mapped);
    assert_eq!(
        gpu.gpu_buffer_get_mapped_range_get_with_copy(buffer, Some(0), Some(4))
            .ok(),
        Some(vec![1, 2, 3, 4])
    );
    gpu.gpu_buffer_unmap(buffer).unwrap();
    assert_eq!(
        gpu.gpu_buffer_map_state(buffer),
        GpuBufferMapState::Unmapped
    );
}
