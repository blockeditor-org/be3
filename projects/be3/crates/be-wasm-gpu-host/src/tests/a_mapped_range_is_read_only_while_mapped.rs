use super::web::*;
use super::*;

#[test]
fn a_mapped_range_is_read_only_while_mapped() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let buffer = gpu.gpu_device_create_buffer(
        device,
        GpuBufferDescriptor {
            size: 16,
            usage: GpuBufferUsage::MAP_WRITE | GpuBufferUsage::COPY_SRC,
            mapped_at_creation: Some(true),
            label: None,
        },
    );
    let written: Vec<u8> = (1..=16).collect();
    gpu.gpu_buffer_get_mapped_range_set_with_copy(GpuBuffer(buffer.0), &written, Some(0), Some(16))
        .unwrap();
    let read = |gpu: &mut Gpu, offset, size| {
        gpu.gpu_buffer_get_mapped_range_get_with_copy(GpuBuffer(buffer.0), Some(offset), Some(size))
            .ok()
    };
    assert_eq!(read(&mut gpu, 0, 8), Some(vec![1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(read(&mut gpu, 8, 4), Some(vec![9, 10, 11, 12]));
    assert_eq!(read(&mut gpu, 2, 4), None, "a misaligned read is refused");
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    assert_eq!(
        read(&mut gpu, 0, 8),
        None,
        "a read of an unmapped buffer is refused"
    );
}
