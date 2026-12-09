use super::web::*;
use super::*;

/// A map of a buffer written but never submitted does not leave a paced poll waiting for a
/// submit that is not coming: the device takes the write with the map, and the next poll,
/// though it does not wait, delivers it. (A paced poll that waited and saw nothing finish
/// would leave what is owed for a later poll rather than spin.)
#[test]
fn a_paced_poll_delivers_a_map_of_a_write_never_submitted() {
    let mut gpu = gpu();
        gpu.pace();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let queue = gpu.gpu_device_queue(device);
    let buffer = gpu.gpu_device_create_buffer(
        device,
        GpuBufferDescriptor {
            size: 16,
            usage: GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST,
            mapped_at_creation: None,
            label: None,
        },
    );
    gpu.gpu_queue_write_buffer_with_copy(queue, GpuBuffer(buffer.0), 0, &[1; 16], None, None)
        .unwrap();
    gpu.gpu_buffer_map_async(
        GpuBuffer(buffer.0),
        GpuMapMode::READ,
        None,
        None,
        be_wasm_ops::local::Promise::new(3),
    );
    assert_eq!(gpu.outstanding(), 1, "the map is owed until delivered");
    let settled = gpu.settle(false, &[]);
    assert!(
        settled.iter().any(|settled| settled.ticket == 3),
        "the next poll delivers the map"
    );
    assert_eq!(gpu.outstanding(), 0);
}
